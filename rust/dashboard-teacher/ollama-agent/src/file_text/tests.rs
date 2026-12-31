//! Translated from tests/test_ai_advice.py: `TestFileText`.

use std::io::Write;

use flate2::Compression;
use flate2::write::DeflateEncoder;

use super::*;
use crate::testing::word;

/// A zip with these files, compressed or not.
fn zip(files: &[(&str, &str)], is_compressed: bool) -> Vec<u8> {
    let small = |number: usize| u16::try_from(number).unwrap().to_le_bytes();
    let large = |number: usize| u32::try_from(number).unwrap().to_le_bytes();
    let (mut zip, mut list) = (Vec::new(), Vec::new());
    for (name, text) in files {
        let place = zip.len();
        let mut data = text.as_bytes().to_vec();
        if is_compressed {
            let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
            encoder.write_all(&data).unwrap();
            data = encoder.finish().unwrap();
        }
        let method = small(if is_compressed { 8 } else { 0 });
        // The version, flags, method, time, date, checksum, sizes and lengths.
        let mut about = [[0; 2], [0; 2], method, [0; 2], [0; 2], [0; 2], [0; 2]].concat();
        about.extend([large(data.len()), large(text.len())].concat());
        about.extend([small(name.len()), small(0)].concat());
        zip.extend([b"PK\x03\x04", &*about, name.as_bytes(), &data].concat());
        list.extend([b"PK\x01\x02\0\0", &*about, &[0; 10], &large(place)].concat());
        list.extend(name.as_bytes());
    }
    let count = small(files.len());
    let end = [
        &[0; 4],
        &count[..],
        &count,
        &large(list.len()),
        &large(zip.len()),
        &[0; 2],
    ];
    let end = [b"PK\x05\x06", &*end.concat()].concat();
    [zip, list, end].concat()
}

#[test]
fn word_files() {
    let text = "<w:document xmlns:w='w'><w:p><w:r><w:t>Hal</w:t><w:t>lo &amp;</w:t></w:r></w:p>\
                <w:p/><w:p/><w:p/><w:p><w:r><w:t>Tweede   alinea</w:t></w:r></w:p></w:document>";
    for is_compressed in [true, false] {
        let file = zip(&[("word/document.xml", text)], is_compressed);
        let found = text_of(file, DOCX);
        assert_eq!(found.as_deref(), Some("Hallo &\n\nTweede alinea"));
    }
    assert_eq!(text_of(word("Plan"), DOCX).as_deref(), Some("Plan"));
}

#[test]
fn slides_in_their_order() {
    let slide = |text: &str| format!("<s xmlns:a='a'><a:p><a:r><a:t>{text}</a:t></a:r></a:p></s>");
    let file = zip(
        &[
            ("ppt/slides/slide10.xml", &slide("Laatste")),
            ("ppt/slides/slide2.xml", &slide("Tweede dia")),
            ("ppt/slides/slide1.xml", &slide("Titel")),
            ("ppt/slides/_rels/slide1.xml.rels", "<x/>"),
        ],
        true,
    );
    let expected = "Dia 1:\nTitel\n\nDia 2:\nTweede dia\n\nDia 10:\nLaatste";
    assert_eq!(text_of(file, PPTX).as_deref(), Some(expected));
}

#[test]
fn sheets_with_their_cells() {
    let file = zip(
        &[
            (
                "xl/workbook.xml",
                "<w xmlns:r='r'><sheets><sheet name='Plan' r:id='a'/></sheets></w>",
            ),
            (
                "xl/_rels/workbook.xml.rels",
                "<r><Relationship Id='a' Target='worksheets/sheet1.xml'/></r>",
            ),
            (
                "xl/sharedStrings.xml",
                "<sst><si><t>Taak</t></si><si><r><t>Uur</t></r><r><t>en</t></r></si></sst>",
            ),
            (
                "xl/worksheets/sheet1.xml",
                "<w><sheetData><row><c t='s'><v>0</v></c><c t='s'><v>1</v></c></row><row><c/></row>\
                 <row><c t='inlineStr'><is><t>Ontwerp</t></is></c><c><v>3.0</v></c></row>\
                 </sheetData></w>",
            ),
        ],
        true,
    );
    let expected = "Blad Plan:\nTaak\tUuren\nOntwerp\t3";
    assert_eq!(text_of(file, XLSX).as_deref(), Some(expected));
}

/// One page, with this content.
fn pdf_file(content: &str) -> Vec<u8> {
    let objects = [
        "<</Type/Catalog/Pages 2 0 R>>".to_string(),
        "<</Type/Pages/Kids[3 0 R]/Count 1>>".into(),
        "<</Type/Page/Parent 2 0 R/MediaBox[0 0 300 300]/Contents 4 0 R\
         /Resources<</Font<</F 5 0 R>>>>>>"
            .into(),
        format!("<</Length {}>>stream\n{content}\nendstream", content.len()),
        "<</Type/Font/Subtype/Type1/BaseFont/Helvetica/Encoding/WinAnsiEncoding>>".into(),
    ];
    let mut file = "%PDF-1.4\n".to_string();
    let mut places = String::from("0000000000 65535 f \n");
    for (number, object) in objects.iter().enumerate() {
        places += &format!("{:010} 00000 n \n", file.len());
        file += &format!("{} 0 obj\n{object}\nendobj\n", number + 1);
    }
    let start = file.len();
    file += &format!("xref\n0 6\n{places}trailer<</Size 6/Root 1 0 R>>\n");
    file += &format!("startxref\n{start}\n%%EOF");
    file.into()
}

#[test]
fn words_and_lines_of_a_pdf() {
    // The second line has no space, but moves its second word. The last one is drawn twice.
    let content = "BT /F 12 Tf 20 200 Td (Planning van de sprint) Tj 0 -14 Td [(Wij) -300 (Af) 40 \
                   (stemmen)] TJ 0 -14 Td (Klaar) Tj ET BT /F 12 Tf 20 172 Td (Klaar) Tj ET";
    let text = text_of(pdf_file(content), PDF).unwrap();
    let lines: Vec<&str> = text.lines().take(3).collect();
    assert_eq!(lines, ["Planning van de sprint", "Wij Afstemmen", "Klaar"]);
}

#[test]
fn what_cannot_be_read_has_no_text() {
    for (file, mime) in [
        ("geen zip", DOCX),
        ("%PDF kapot", PDF),
        ("", XLSX),
        ("x", "video/mp4"),
    ] {
        assert_eq!(text_of(file.into(), mime), None, "{mime}");
    }
    let mut broken = zip(&[("word/document.xml", "<a>")], true);
    assert_eq!(text_of(broken.clone(), DOCX), None);
    // A place far outside the file.
    let at = broken.len() - 6;
    broken[at..at + 4].fill(0xff);
    assert_eq!(text_of(broken, DOCX), None);
    assert!(!has_text("application/msword"));
}
