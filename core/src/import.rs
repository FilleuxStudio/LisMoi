//! Import de documents : .txt, .md, .pdf, .docx, .html.

use anyhow::{bail, Context, Result};
use std::io::Read;
use std::path::Path;

#[derive(Debug, Clone, serde::Serialize)]
pub struct Imported {
    pub text: String,
    /// Le texte est du Markdown (le nettoyage retirera la syntaxe).
    pub markdown: bool,
    pub title: String,
}

pub fn import(path: &Path) -> Result<Imported> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let title = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Document").to_string();
    let (text, markdown) = match ext.as_str() {
        "txt" | "text" => (read_text(path)?, false),
        "md" | "markdown" => (read_text(path)?, true),
        "pdf" => (pdf(path)?, false),
        "docx" => (docx(path)?, false),
        "html" | "htm" => (crate::text::strip_html(&read_text(path)?), false),
        _ => bail!("format non pris en charge : .{ext} (formats acceptés : txt, md, pdf, docx, html)"),
    };
    if text.trim().is_empty() {
        bail!("aucun texte trouvé dans ce fichier (un PDF scanné nécessite une reconnaissance de texte)");
    }
    Ok(Imported { text, markdown, title })
}

fn read_text(path: &Path) -> Result<String> {
    let bytes = std::fs::read(path).with_context(|| format!("lecture de {}", path.display()))?;
    Ok(match String::from_utf8(bytes) {
        Ok(s) => s,
        // Fichiers Windows anciens : Latin-1.
        Err(e) => e.into_bytes().iter().map(|&b| b as char).collect(),
    })
}

fn pdf(path: &Path) -> Result<String> {
    let bytes = std::fs::read(path)?;
    // pdf-extract peut paniquer sur des PDF exotiques : on isole l'appel.
    let res = std::panic::catch_unwind(move || pdf_extract::extract_text_from_mem(&bytes));
    match res {
        Ok(Ok(t)) => Ok(pdf_reflow(&t)),
        Ok(Err(e)) => bail!("PDF illisible : {e}"),
        Err(_) => bail!("PDF illisible (structure non prise en charge). Astuce : copiez le texte et collez-le."),
    }
}

/// Reconstitue les paragraphes d'un texte extrait de PDF.
///
/// Dans un PDF, chaque ligne est souvent séparée par une ligne vide : on ne peut pas s'y fier. Une ligne termine un
/// paragraphe si elle finit par une ponctuation forte et qu'elle est nettement plus courte que les lignes pleines,
/// ou si c'est un titre (ligne courte suivie d'une majuscule). Les mots coupés en fin de ligne sont recollés.
pub fn pdf_reflow(raw: &str) -> String {
    let lines: Vec<&str> = raw.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if lines.is_empty() {
        return String::new();
    }
    let mut lens: Vec<usize> = lines.iter().map(|l| l.chars().count()).collect();
    lens.sort_unstable();
    let full = lens[(lens.len() * 4 / 5).min(lens.len() - 1)].max(20) as f32;

    let mut out = String::new();
    for (i, line) in lines.iter().enumerate() {
        let next = lines.get(i + 1);
        let len = line.chars().count() as f32;
        let last = line.chars().last().unwrap_or(' ');
        let next_first = next.and_then(|n| n.chars().next()).unwrap_or(' ');
        let next_starts_upper = next_first.is_uppercase() || next_first.is_numeric();

        if last == '-' && next_first.is_lowercase() {
            out.push_str(&line[..line.len() - 1]);
            continue;
        }
        out.push_str(line);
        let ends_sentence = matches!(last, '.' | '!' | '?' | ':' | '…' | '»' | ')' | '"');
        let short = len < 0.9 * full;
        let heading = !ends_sentence && len < 0.6 * full && next_starts_upper && !matches!(last, ',' | ';');
        if next.is_none() {
            break;
        }
        if (ends_sentence && short && next_starts_upper) || heading {
            if heading && !matches!(last, '.' | '!' | '?') {
                out.push('.');
            }
            out.push_str("\n\n");
        } else {
            out.push(' ');
        }
    }
    out
}

fn docx(path: &Path) -> Result<String> {
    let file = std::fs::File::open(path)?;
    let mut zip = zip::ZipArchive::new(file).context("fichier .docx invalide")?;
    let mut xml = String::new();
    zip.by_name("word/document.xml").context("fichier .docx invalide")?.read_to_string(&mut xml)?;
    let mut reader = quick_xml::Reader::from_str(&xml);
    let mut out = String::new();
    let mut in_text = false;
    loop {
        match reader.read_event()? {
            quick_xml::events::Event::Start(e) if e.name().as_ref() == b"w:t" => in_text = true,
            quick_xml::events::Event::End(e) if e.name().as_ref() == b"w:t" => in_text = false,
            quick_xml::events::Event::End(e) if e.name().as_ref() == b"w:p" => out.push_str("\n\n"),
            quick_xml::events::Event::Empty(e) if e.name().as_ref() == b"w:tab" => out.push(' '),
            quick_xml::events::Event::Empty(e) if e.name().as_ref() == b"w:br" => out.push('\n'),
            quick_xml::events::Event::Text(t) if in_text => out.push_str(&t.unescape()?),
            quick_xml::events::Event::Eof => break,
            _ => {}
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::pdf_reflow;

    #[test]
    fn reflows_pdf_lines() {
        let raw = "1. Introduction\n\nLes modèles de diffusion génèrent des images réalistes et leur\n\nentraîne-\n\nment est coûteux en calcul, ce qui limite leur usage.\n\nUn second paragraphe commence ici.\n";
        assert_eq!(
            pdf_reflow(raw),
            "1. Introduction.\n\nLes modèles de diffusion génèrent des images réalistes et leur entraînement est coûteux en calcul, ce qui limite leur usage.\n\nUn second paragraphe commence ici."
        );
    }
}
