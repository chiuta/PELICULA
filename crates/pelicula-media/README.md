# pelicula-media

Motor media propriu al PELICULA, în Rust pur, fără dependențe, pe mai multe fire.

**Ce face:** redimensionare (nucleu triunghiular separabil, corectă și la micșorare), conversie RGBA → YUV 4:2:0 (BT.709, domeniu limitat), estompare cu pătrat pe o zonă, suprapunere cu transparență.

**Ce NU face:** nu este un înlocuitor al FFmpeg. Nu citește și nu scrie containere (MP4, MKV, WebM) și nu codifică/decodifică video (H.264, HEVC, VP9, AV1). Pentru acestea PELICULA folosește în continuare FFmpeg (sau motorul nativ AVI/MJPEG).

## Măsurători

`cargo run --release -p pelicula-media --example bench` — cadre 1920×1080, 120 de cadre, mașină cu 2 nuclee. FFmpeg rulează ca proces separat, cu `bilinear`, deci cifrele lui includ pornirea procesului.

| Operație | pelicula-media | FFmpeg |
| --- | --- | --- |
| scalare 1080p → 720p | ~140–155 cadre/s | ~100–110 cadre/s |
| RGBA → YUV 4:2:0 | ~475–490 cadre/s | ~495–535 cadre/s |

Concluzie onestă: la scalare câștigul vine din folosirea tuturor nucleelor; la conversie suntem la paritate. Nu am măsurat pe mașini cu mai multe nuclee sau cu GPU, iar FFmpeg are căi SIMD scrise de mână și accelerare hardware pe care motorul acesta nu le are.
