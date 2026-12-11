// SPDX-License-Identifier: Apache-2.0
//! `guide-track` și `heatmap`: ghidul HTML care își notează, în browserul cititorului, până la ce pas a ajuns, fără
//! să trimită nimic nicăieri. Cititorul apasă „Exportă progresul” și trimite autorului un mic fișier JSON; autorul
//! rulează `pelicula heatmap *.json` și vede unde se pierd cititorii. Fără telemetrie, fără server.

use crate::guide::{html, Rendered};
use crate::tr;
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Progress {
    pub format: String,
    pub ghid: String,
    pub pasi: usize,
    /// Cel mai îndepărtat pas văzut (1-based); 0 = niciunul.
    pub ajuns: usize,
}

const FORMAT: &str = "pelicula-progres-v1";

/// Ghidul obișnuit, plus scriptul care urmărește pasul vizibil și butonul de export.
pub fn tracked_html(title: &str, steps: &[Rendered]) -> String {
    let cfg = serde_json::json!({"t": title, "n": steps.len(), "f": FORMAT, "b": tr!("Exportă progresul"), "m": tr!("Fișierul de progres conține doar numele ghidului și pasul la care ați ajuns.")});
    let script = format!(
        "<p><button id=\"px\" style=\"font:inherit;padding:.4rem .8rem\"></button> <span class=\"n\" id=\"pm\"></span></p>\n<script>\nvar C={c},max=0;\nfunction note(){{try{{localStorage.setItem('pelicula-progres:'+C.t,String(max))}}catch(e){{}}}}\ntry{{max=parseInt(localStorage.getItem('pelicula-progres:'+C.t)||'0',10)||0}}catch(e){{}}\nvar li=document.querySelectorAll('ol > li');\nif('IntersectionObserver' in window){{var o=new IntersectionObserver(function(es){{es.forEach(function(e){{if(e.isIntersecting){{var k=Array.prototype.indexOf.call(li,e.target)+1;if(k>max){{max=k;note()}}}}}})}},{{threshold:0.5}});li.forEach(function(x){{o.observe(x)}})}}\nvar b=document.getElementById('px');b.textContent=C.b;document.getElementById('pm').textContent=C.m;\nb.onclick=function(){{var j=JSON.stringify({{format:C.f,ghid:C.t,pasi:C.n,ajuns:max}});var a=document.createElement('a');a.href=URL.createObjectURL(new Blob([j],{{type:'application/json'}}));a.download='progres.json';document.body.appendChild(a);a.click();a.remove()}};\n</script>\n",
        c = serde_json::to_string(&cfg).unwrap_or_default().replace("</", "<\\/")
    );
    html(title, steps).replace("</body>", &format!("{script}</body>"))
}

pub fn parse(data: &[u8]) -> Result<Progress> {
    let p: Progress = serde_json::from_slice(data).map_err(|_| anyhow::anyhow!("{}", tr!("fișier de progres nevalid")))?;
    if p.format != FORMAT || p.pasi == 0 || p.ajuns > p.pasi {
        bail!("{}", tr!("fișier de progres nevalid"));
    }
    Ok(p)
}

/// Câți cititori au ajuns cel puțin la fiecare pas (indicele 0 = pasul 1). Fișierele pentru alt ghid sau cu alt
/// număr de pași se refuză: nu se amestecă ghiduri diferite.
pub fn reach(all: &[Progress]) -> Result<Vec<usize>> {
    let Some(first) = all.first() else { bail!("{}", tr!("niciun fișier de progres")) };
    if all.iter().any(|p| p.ghid != first.ghid || p.pasi != first.pasi) {
        bail!("{}", tr!("fișierele de progres sunt de la ghiduri diferite"));
    }
    Ok((1..=first.pasi).map(|k| all.iter().filter(|p| p.ajuns >= k).count()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(g: &str, n: usize, a: usize) -> Progress {
        Progress { format: FORMAT.into(), ghid: g.into(), pasi: n, ajuns: a }
    }

    #[test]
    fn reach_counts_readers_per_step() {
        let r = reach(&[p("g", 4, 4), p("g", 4, 2), p("g", 4, 0), p("g", 4, 2)]).unwrap();
        assert_eq!(r, vec![3, 3, 1, 1]);
    }

    #[test]
    fn different_guides_are_not_mixed_and_nothing_is_refused() {
        assert!(reach(&[p("a", 3, 1), p("b", 3, 1)]).is_err());
        assert!(reach(&[p("a", 3, 1), p("a", 4, 1)]).is_err());
        assert!(reach(&[]).is_err());
    }

    #[test]
    fn parse_rejects_forged_progress() {
        assert!(parse(br#"{"format":"x","ghid":"g","pasi":3,"ajuns":1}"#).is_err());
        assert!(parse(br#"{"format":"pelicula-progres-v1","ghid":"g","pasi":3,"ajuns":9}"#).is_err());
        assert!(parse(b"nu e json").is_err());
        assert!(parse(br#"{"format":"pelicula-progres-v1","ghid":"g","pasi":3,"ajuns":2}"#).is_ok());
    }

    #[test]
    fn tracked_page_keeps_the_guide_and_adds_the_export() {
        let h = tracked_html("G </script>", &[Rendered { text: "a".into(), image: None }]);
        assert!(h.contains("<ol>") && h.contains("IntersectionObserver") && h.contains("pelicula-progres-v1"));
        assert_eq!(h.matches("</script>").count(), 1);
    }
}
