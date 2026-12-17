use cosmic_glass::fonts::{FACES, MONO, TEXT, pick};

fn database() -> fontdb::Database {
    let mut db = fontdb::Database::new();
    for face in FACES {
        db.load_font_data(face.to_vec());
    }
    db
}

fn weight_found(db: &fontdb::Database, family: &str, weight: u16) -> Option<u16> {
    let query = fontdb::Query {
        families: &[fontdb::Family::Name(family)],
        weight: fontdb::Weight(weight),
        ..Default::default()
    };
    db.query(&query).and_then(|id| db.face(id)).map(|face| face.weight.0)
}

#[test]
fn bundled_faces_have_their_families_and_weights() {
    let db = database();
    for weight in [400, 500, 600] {
        assert_eq!(weight_found(&db, TEXT, weight), Some(weight), "{TEXT} {weight}");
    }
    for weight in [400, 500] {
        assert_eq!(weight_found(&db, MONO, weight), Some(weight), "{MONO} {weight}");
    }
}

#[test]
fn a_missing_family_falls_back_to_the_bundled_one() {
    assert_eq!(pick(Some("Nope"), TEXT, &|_| false), Some(TEXT.to_string()));
    assert_eq!(pick(Some("Inter"), TEXT, &|f| f == "Inter"), Some("Inter".to_string()));
    assert_eq!(pick(None, TEXT, &|_| true), None);
}
