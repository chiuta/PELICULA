// SPDX-License-Identifier: Apache-2.0
//! Efecte video pentru cameră, exprimate ca filtre FFmpeg standard.
//! Numele sunt chei stabile (salvate în setări); denumirile afișate sunt în `i18n` (`fx_<cheie>`).

use crate::tr;
use anyhow::{bail, Result};

/// (cheie, filtru FFmpeg)
pub const CATALOG: &[(&str, &str)] = &[
    ("mirror", "hflip"),
    ("flip", "vflip"),
    ("gray", "hue=s=0"),
    ("sepia", "colorchannelmixer=.393:.769:.189:0:.349:.686:.168:0:.272:.534:.131"),
    ("negative", "negate"),
    ("blur", "boxblur=6:1"),
    ("pixel", "scale=iw/12:ih/12:flags=neighbor,scale=iw*12:ih*12:flags=neighbor"),
    ("edges", "edgedetect=low=0.1:high=0.3"),
    ("vignette", "vignette=PI/4"),
    ("sharpen", "unsharp=5:5:1.2"),
    ("warm", "colorchannelmixer=rr=1.12:bb=0.88"),
    ("cool", "colorchannelmixer=rr=0.88:bb=1.12"),
    ("vivid", "eq=saturation=1.6:contrast=1.08"),
    ("poster", "format=rgb24,lutrgb=r='trunc(val/64)*64':g='trunc(val/64)*64':b='trunc(val/64)*64'"),
    ("oldfilm", "hue=s=0,noise=alls=18:allf=t,vignette=PI/4"),
    ("glitch", "rgbashift=rh=6:bh=-6"),
    // Fundal verde făcut transparent: în imaginea-în-imagine rămâne doar persoana.
    ("greenscreen", "chromakey=0x00d000:0.20:0.08"),
];

pub fn filter_of(key: &str) -> Option<&'static str> {
    CATALOG.iter().find(|(k, _)| *k == key).map(|(_, f)| *f)
}

/// Lanțul de filtre pentru o listă de efecte. Cheile necunoscute sunt respinse:
/// în graficul de filtre nu ajunge niciodată text scris de utilizator.
pub fn chain(keys: &[String]) -> Result<Vec<&'static str>> {
    let mut out = Vec::new();
    for k in keys {
        match filter_of(k) {
            Some(f) => out.push(f),
            None => bail!("{}", tr!("efect necunoscut „{}”; vezi `pelicula effects`", k)),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chain_validates_and_every_effect_is_named_in_all_languages() {
        assert_eq!(chain(&["mirror".into(), "gray".into()]).unwrap(), vec!["hflip", "hue=s=0"]);
        assert!(chain(&["hflip[x];movie=/etc/passwd".into()]).is_err());
        for (key, _) in CATALOG {
            let name = format!("fx_{key}");
            assert!(crate::i18n::keys().contains(&name.as_str()), "lipsește traducerea pentru {name}");
        }
    }
}
