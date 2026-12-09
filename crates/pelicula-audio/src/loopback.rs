// SPDX-License-Identifier: Apache-2.0
//! Captura sunetului redat de sistem („ce se aude”).
//!
//! Pe Windows se folosește WASAPI în mod loopback, prin biblioteca `cpal`: un flux
//! de *intrare* deschis pe dispozitivul implicit de *ieșire* primește amestecul
//! redat de sistem. Eșantioanele sunt aduse la formatul țintă (i16, canale,
//! frecvență) cu funcțiile pure din [`crate::convert`] și scrise în [`PcmWriter`].
//! În liniște WASAPI nu livrează nimic; golurile le umple serverul PCM.
//!
//! Pe celelalte sisteme funcțiile întorc o eroare: acolo sunetul sistemului se
//! ia direct cu FFmpeg (PulseAudio/PipeWire, respectiv un dispozitiv virtual).

use crate::{PcmFormat, PcmWriter};
use anyhow::Result;
#[allow(unused_imports)]
use pelicula_msg::tr;

/// Mesajul întors în afara Windows.
pub const UNSUPPORTED: &str = "captura nativă a sunetului de sistem este disponibilă doar pe Windows";

/// O captură pornită; se oprește cu [`LoopbackHandle::stop`] sau la eliberare.
pub struct LoopbackHandle {
    device_format: PcmFormat,
    #[cfg(windows)]
    inner: Option<imp::Running>,
}

impl LoopbackHandle {
    /// Formatul nativ al amestecului dispozitivului (înainte de conversie).
    pub fn device_format(&self) -> PcmFormat {
        self.device_format
    }

    /// Ultima eroare raportată de fluxul audio în timpul capturii (de exemplu dispozitiv deconectat).
    pub fn last_error(&self) -> Option<String> {
        #[cfg(windows)]
        {
            self.inner.as_ref().and_then(|r| r.last_error())
        }
        #[cfg(not(windows))]
        {
            None
        }
    }

    /// Oprește captura și așteaptă închiderea fluxului.
    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        #[cfg(windows)]
        if let Some(running) = self.inner.take() {
            running.stop();
        }
    }
}

impl Drop for LoopbackHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Formatul nativ al dispozitivului implicit de redare, pentru cine vrea să
/// configureze serverul PCM direct cu el și să evite reeșantionarea.
pub fn default_output_format() -> Result<PcmFormat> {
    #[cfg(windows)]
    {
        imp::default_output_format()
    }
    #[cfg(not(windows))]
    {
        anyhow::bail!(UNSUPPORTED)
    }
}

/// Pornește captura sunetului de sistem și scrie în `writer` eșantioane în formatul `target`.
/// Dacă dispozitivul lucrează la altă frecvență sau cu alt număr de canale, se convertește.
pub fn start_system_audio(writer: PcmWriter, target: PcmFormat) -> Result<LoopbackHandle> {
    target.validate()?;
    #[cfg(windows)]
    {
        let (running, device_format) = imp::start(writer, target)?;
        Ok(LoopbackHandle { device_format, inner: Some(running) })
    }
    #[cfg(not(windows))]
    {
        let _ = writer;
        anyhow::bail!(UNSUPPORTED)
    }
}

#[cfg(windows)]
mod imp {
    use crate::convert::{Converter, ToI16};
    use crate::{PcmFormat, PcmWriter};
    use anyhow::{anyhow, bail, Context, Result};
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{Device, InputCallbackInfo, SampleFormat, SizedSample, Stream, StreamConfig, SupportedStreamConfig};
    use pelicula_msg::tr;
    use std::sync::mpsc::{self, Sender};
    use std::sync::{Arc, Mutex};
    use std::thread::{self, JoinHandle};
    use std::time::Duration;

    type LastError = Arc<Mutex<Option<String>>>;

    /// Firul care ține fluxul deschis (fluxul se creează și se eliberează pe același fir).
    pub struct Running {
        stop: Sender<()>,
        thread: JoinHandle<()>,
        last_error: LastError,
    }

    impl Running {
        pub fn last_error(&self) -> Option<String> {
            self.last_error.lock().unwrap_or_else(|e| e.into_inner()).clone()
        }

        pub fn stop(self) {
            let _ = self.stop.send(());
            let _ = self.thread.join();
        }
    }

    fn default_device() -> Result<(Device, SupportedStreamConfig)> {
        let device = cpal::default_host().default_output_device().ok_or_else(|| anyhow!("{}", tr!("nu există niciun dispozitiv de redare implicit")))?;
        let config = device.default_output_config().map_err(|e| anyhow!("{}", tr!("nu pot afla formatul dispozitivului de redare: {}", e)))?;
        Ok((device, config))
    }

    fn format_of(config: &SupportedStreamConfig) -> PcmFormat {
        PcmFormat { sample_rate: config.sample_rate(), channels: config.channels() }
    }

    pub fn default_output_format() -> Result<PcmFormat> {
        Ok(format_of(&default_device()?.1))
    }

    fn build<T>(device: &Device, config: StreamConfig, source: PcmFormat, target: PcmFormat, writer: PcmWriter, last_error: LastError) -> Result<Stream>
    where
        T: SizedSample + ToI16,
    {
        let mut converter = Converter::new(source, target);
        let mut out: Vec<i16> = Vec::new();
        let on_data = move |data: &[T], _: &InputCallbackInfo| {
            converter.convert(data, &mut out);
            writer.write(&out);
        };
        let on_error = move |e: cpal::Error| {
            *last_error.lock().unwrap_or_else(|p| p.into_inner()) = Some(e.to_string());
        };
        // Flux de intrare pe un dispozitiv de redare: cpal îl deschide în mod loopback.
        device
            .build_input_stream(config, on_data, on_error, None)
            .map_err(|e| anyhow!("{}", tr!("nu pot deschide captura sunetului de sistem (WASAPI loopback): {}", e)))
    }

    fn open(writer: PcmWriter, target: PcmFormat, last_error: LastError) -> Result<(Stream, PcmFormat)> {
        let (device, supported) = default_device()?;
        let source = format_of(&supported);
        let config = supported.config();
        let stream = match supported.sample_format() {
            SampleFormat::F32 => build::<f32>(&device, config, source, target, writer, last_error)?,
            SampleFormat::I16 => build::<i16>(&device, config, source, target, writer, last_error)?,
            SampleFormat::U16 => build::<u16>(&device, config, source, target, writer, last_error)?,
            SampleFormat::I32 => build::<i32>(&device, config, source, target, writer, last_error)?,
            other => bail!("{}", tr!("format de eșantion nesuportat al dispozitivului de redare: {}", other)),
        };
        stream.play().map_err(|e| anyhow!("{}", tr!("nu pot porni captura sunetului de sistem: {}", e)))?;
        Ok((stream, source))
    }

    pub fn start(writer: PcmWriter, target: PcmFormat) -> Result<(Running, PcmFormat)> {
        let last_error: LastError = Arc::new(Mutex::new(None));
        let (stop_tx, stop_rx) = mpsc::channel::<()>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<PcmFormat>>();
        let errors = Arc::clone(&last_error);
        let thread = thread::Builder::new()
            .name("pelicula-loopback".into())
            .spawn(move || match open(writer, target, errors) {
                Ok((stream, source)) => {
                    let _ = ready_tx.send(Ok(source));
                    let _ = stop_rx.recv(); // până la oprire sau până dispare mânerul
                    drop(stream);
                }
                Err(e) => {
                    let _ = ready_tx.send(Err(e));
                }
            })
            .context(tr!("nu pot porni firul de captură a sunetului"))?;
        match ready_rx.recv_timeout(Duration::from_secs(10)) {
            Ok(Ok(source)) => Ok((Running { stop: stop_tx, thread, last_error }, source)),
            Ok(Err(e)) => {
                let _ = thread.join();
                Err(e)
            }
            Err(_) => bail!("{}", tr!("dispozitivul de redare nu a răspuns la deschiderea capturii")),
        }
    }
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;
    use crate::PcmServer;

    #[test]
    fn in_afara_windows_eroare_clara() {
        let format = PcmFormat { sample_rate: 48_000, channels: 2 };
        let server = PcmServer::start(format).unwrap();
        let err = start_system_audio(server.writer(), format).err().expect("trebuie să eșueze");
        assert_eq!(err.to_string(), UNSUPPORTED);
        assert_eq!(default_output_format().unwrap_err().to_string(), UNSUPPORTED);
        server.stop();
    }
}
