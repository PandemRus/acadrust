//! The layer plot style (390) of R2000+ files is the Normal record of the
//! named object dictionary's ACAD_PLOTSTYLENAME dictionary. Files written by
//! other programs may also carry a second dictionary with default holding its
//! own Normal record (a stray ACDBDICTIONARYWDFLT entry in the NOD). A
//! document like that made the writer emit a different 390 from run to run,
//! because the dictionary was found by scanning the object map, which follows
//! HashMap order.

use acadrust::objects::{Dictionary, DictionaryWithDefault, ObjectType, PlaceHolder};
use acadrust::types::DxfVersion;
use acadrust::{CadDocument, DxfReader, DxfWriter, Handle};
use std::io::Cursor;

const VERSIONS: [DxfVersion; 6] = [
    DxfVersion::AC1015,
    DxfVersion::AC1018,
    DxfVersion::AC1021,
    DxfVersion::AC1024,
    DxfVersion::AC1027,
    DxfVersion::AC1032,
];

/// The Normal record of ACAD_PLOTSTYLENAME in a new document.
fn canonical_normal(doc: &CadDocument) -> Handle {
    match doc.objects.get(&doc.header.acad_plotstylename_dict_handle) {
        Some(ObjectType::DictionaryWithDefault(dict)) => dict.default_handle,
        other => panic!("new document: {other:?}"),
    }
}

/// A document like the report's file: the ACAD_PLOTSTYLENAME dictionary with
/// default a new document always has, plus (with `with_stray`) a second
/// dictionary with default under a stray NOD entry, holding its own Normal
/// record. Returns the two candidate records: ACAD_PLOTSTYLENAME's Normal and
/// the stray's.
fn doc_with_stray_default_dict(
    version: DxfVersion,
    with_stray: bool,
) -> (CadDocument, Handle, Handle) {
    let mut doc = CadDocument::with_version(version);
    let nod_handle = doc.header.named_objects_dict_handle;
    let normal = canonical_normal(&doc);
    let mut stray_normal = Handle::NULL;

    if with_stray {
        let mut stray = DictionaryWithDefault::new();
        stray.handle = doc.allocate_handle();
        stray.owner = nod_handle;
        let mut record = PlaceHolder::new();
        record.handle = doc.allocate_handle();
        record.owner = stray.handle;
        stray.default_handle = record.handle;
        stray.entries.push(("Normal".to_string(), record.handle));
        stray_normal = record.handle;
        let stray_handle = stray.handle;
        doc.objects
            .insert(stray.handle, ObjectType::DictionaryWithDefault(stray));
        doc.objects
            .insert(record.handle, ObjectType::PlaceHolder(record));
        match doc.objects.get_mut(&nod_handle) {
            Some(ObjectType::Dictionary(nod)) => {
                nod.add_entry("ACDBDICTIONARYWDFLT", stray_handle);
            }
            other => panic!("new document: {other:?}"),
        }
    }
    (doc, normal, stray_normal)
}

/// The 390 the writer gave layer "0" (its own plot style handle is null, so
/// the writer substitutes the Normal plot style), read back from the file.
/// A fresh document per call: the object map is a new HashMap every time, so
/// a run-to-run dependent choice shows up as two different handles.
fn written_layer_plot_style(version: DxfVersion, with_stray: bool) -> (Handle, Handle, Handle) {
    let (doc, normal, stray) = doc_with_stray_default_dict(version, with_stray);
    let dxf = DxfWriter::new(&doc).write_to_vec().expect("write dxf");
    let back = DxfReader::from_reader(Cursor::new(dxf))
        .expect("open written dxf")
        .read()
        .expect("read written dxf");
    let layer = back
        .layers
        .iter()
        .find(|layer| layer.name == "0")
        .expect("layer 0");
    (layer.plotstyle_handle, normal, stray)
}

#[test]
fn layer_plot_style_is_the_normal_of_acad_plotstylename() {
    for version in VERSIONS {
        for _ in 0..16 {
            let (handle, normal, stray) = written_layer_plot_style(version, true);
            assert_ne!(normal, stray, "{version:?}: test setup");
            assert_eq!(
                handle, normal,
                "{version:?}: 390 must be ACAD_PLOTSTYLENAME's Normal record in every run"
            );
        }
    }
}

#[test]
fn without_a_stray_the_normal_is_written_as_before() {
    for version in VERSIONS {
        let (handle, normal, _) = written_layer_plot_style(version, false);
        assert_eq!(handle, normal, "{version:?}");
    }
}

#[test]
fn the_stray_dictionary_never_becomes_the_layer_plot_style() {
    // Whatever the plot style table looks like — the NOD entry is gone, or
    // the entry is there but the dictionary is plain, the way the report's
    // file stores it — the stray dictionary's Normal record stays outside
    // the layers' 390: the record does not live in the plot style table.
    for version in [DxfVersion::AC1015, DxfVersion::AC1021, DxfVersion::AC1032] {
        let (mut doc, _, _) = doc_with_stray_default_dict(version, true);
        let nod_handle = doc.header.named_objects_dict_handle;
        let plot_handle = doc.header.acad_plotstylename_dict_handle;

        // The NOD lists no ACAD_PLOTSTYLENAME at all.
        match doc.objects.get_mut(&nod_handle) {
            Some(ObjectType::Dictionary(nod)) => nod.remove("ACAD_PLOTSTYLENAME"),
            other => panic!("new document: {other:?}"),
        };
        let dxf = DxfWriter::new(&doc).write_to_vec().expect("write dxf");
        let back = DxfReader::from_reader(Cursor::new(dxf))
            .expect("open written dxf")
            .read()
            .expect("read written dxf");
        let layer = back
            .layers
            .iter()
            .find(|layer| layer.name == "0")
            .expect("layer 0");
        assert!(
            layer.plotstyle_handle.is_null(),
            "{version:?}: no plot style table, no 390"
        );

        // The NOD lists ACAD_PLOTSTYLENAME, but the dictionary is a plain
        // one carrying the same entries.
        let (entries, owner, normal) = match doc.objects.get(&plot_handle) {
            Some(ObjectType::DictionaryWithDefault(dict)) => (
                dict.entries.clone(),
                dict.owner,
                dict.entries
                    .iter()
                    .find(|(name, _)| name == "Normal")
                    .map(|(_, handle)| *handle)
                    .expect("Normal entry"),
            ),
            other => panic!("new document: {other:?}"),
        };
        let mut plain = Dictionary::new();
        plain.handle = plot_handle;
        plain.owner = owner;
        plain.entries = entries;
        doc.objects
            .insert(plot_handle, ObjectType::Dictionary(plain));
        assert!(matches!(
            doc.objects.get(&normal),
            Some(ObjectType::PlaceHolder(_))
        ));
        let dxf = DxfWriter::new(&doc).write_to_vec().expect("write dxf");
        let back = DxfReader::from_reader(Cursor::new(dxf))
            .expect("open written dxf")
            .read()
            .expect("read written dxf");
        let layer = back
            .layers
            .iter()
            .find(|layer| layer.name == "0")
            .expect("layer 0");
        assert!(
            layer.plotstyle_handle.is_null(),
            "{version:?}: a plain dictionary has no default record to point at"
        );
    }
}
