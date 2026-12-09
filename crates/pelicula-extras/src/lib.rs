// SPDX-License-Identifier: Apache-2.0
//! PELICULA — funcții suplimentare: captură cu derulare (capturi lungi) și OCR.
//!
//! * [`stitch`] / [`stitch_with_report`] lipesc cadre succesive ale aceleiași ferestre într-o singură imagine înaltă;
//! * [`capture_scrolling`] conduce bucla „captură – derulare – așteptare”, cu captura propriu-zisă injectată de apelant;
//! * [`x11_scroll`] trimite rotița mouse-ului prin extensia XTEST (doar Linux/X11);
//! * [`ocr`], [`ocr_image`] și [`Tesseract`] citesc textul dintr-o imagine prin programul extern `tesseract`
//!   (opțional la rulare, niciodată legat în executabil).

mod ocr;
mod scroll;
mod stitch;

pub use ocr::{ocr, ocr_available, ocr_image, ocr_languages, parse_language_list, prepare_for_ocr, validate_language, Tesseract, TESSERACT_ENV};
pub use scroll::{capture_scrolling, same_view, x11_pointer, x11_scroll};
pub use stitch::{stitch, stitch_with_report, PairShift, StitchReport, MAX_OUTPUT_HEIGHT};
