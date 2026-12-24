//! The committed schema is generated, so it has to still be what the types say.

use qctl::schema;

use crate::common;

/// A change to the types that forgets to regenerate it is a defect in itself:
/// editors would read one contract while the binary enforced another.
#[test]
fn the_committed_schema_is_what_the_types_say() {
    let generated = schema::generated().expect("generate");
    let committed = common::crate_file(schema::COMMITTED);
    assert_eq!(
        committed, generated,
        "run `qctl schema` and commit the result"
    );
}
