//! DXF ACAD_TABLE: border visibility is its own group (289/285/286/288) and
//! its own legacy override bit (0x4000 << edge), not a rider on line weight.
//!
//! The reader used to fold 279|289 into the single weight bit 0x400, so a
//! cell overriding only visibility could not be told from one overriding
//! only weight; the writer emitted the pair weight+visibility under the
//! weight bit alone. A visibility-only override was dropped entirely.

use std::io::Cursor;

use acadrust::entities::{CellStyle, EntityType, Table, TableCell};
use acadrust::types::{DxfVersion, LineWeight, Vector3};
use acadrust::{CadDocument, DxfReader, DxfWriter};

fn dxf_roundtrip_cell(cell: TableCell) -> (String, TableCell) {
    let mut doc = CadDocument::with_version(DxfVersion::AC1032);
    let mut table = Table::new(Vector3::ZERO, 2, 2);
    table.rows[1].cells[0] = cell;
    let handle = doc.add_entity(EntityType::Table(Box::new(table))).unwrap();
    let dxf = DxfWriter::new(&doc).write_to_vec().unwrap();
    let text = String::from_utf8_lossy(&dxf).into_owned();
    let back = DxfReader::from_reader(Cursor::new(dxf))
        .unwrap()
        .read()
        .unwrap();
    let Some(EntityType::Table(table)) = back.get_entity(handle) else {
        panic!("table lost");
    };
    (text, table.rows[1].cells[0].clone())
}

fn has_group(dxf: &str, code: i32) -> bool {
    dxf.lines().any(|line| line.trim() == code.to_string())
}

#[test]
fn dxf_cell_visibility_only_override() {
    let mut cell = TableCell::text("lab");
    let mut style = CellStyle::new();
    // Legacy word: top-edge visibility (0x4000), no weight (0x400).
    style.override_flags = 0x4000;
    style.legacy_override_bits = true;
    style.top_border.invisible = false;
    cell.style = Some(style);

    let (dxf, back) = dxf_roundtrip_cell(cell);
    assert!(has_group(&dxf, 289), "visibility group 289 must be written");
    assert!(
        !has_group(&dxf, 279),
        "weight group 279 must not ride along with visibility"
    );
    let flags = back.style.as_ref().unwrap().override_flags;
    assert_eq!(flags & 0x4000, 0x4000, "visibility bit survives");
    assert_eq!(flags & 0x400, 0, "no weight bit appears");
}

#[test]
fn dxf_cell_weight_only_override() {
    let mut cell = TableCell::text("lab");
    let mut style = CellStyle::new();
    // Legacy word: top-edge weight (0x400), no visibility (0x4000).
    style.override_flags = 0x400;
    style.legacy_override_bits = true;
    style.top_border.line_weight = LineWeight::from_value(50);
    style.top_border.invisible = false;
    cell.style = Some(style);

    let (dxf, back) = dxf_roundtrip_cell(cell);
    assert!(has_group(&dxf, 279), "weight group 279 must be written");
    assert!(
        !has_group(&dxf, 289),
        "visibility group 289 must not ride along with weight"
    );
    let flags = back.style.as_ref().unwrap().override_flags;
    assert_eq!(flags & 0x400, 0x400, "weight bit survives");
    assert_eq!(flags & 0x4000, 0, "no visibility bit appears");
    assert_eq!(
        back.style.as_ref().unwrap().top_border.line_weight,
        LineWeight::from_value(50),
        "weight value survives"
    );
}
