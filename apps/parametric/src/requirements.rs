//! What the shapes of a model are for, as far as somebody said it, `hsa.requirements/v1`: a block of
//! its own in the model. A model that has none asks for nothing.

use serde_json::{Value, json};

use crate::expr::Expr;
use crate::model::{Out, Reader};

pub const SCHEMA: &str = "hsa.requirements/v1";

#[derive(Clone, Debug, PartialEq)]
pub struct Requirements {}

impl Requirements {
    pub(crate) fn read(r: &mut Reader, v: &Value, path: &str) -> Option<Requirements> {
        let o = r.object(v, path, &["schema"])?;
        r.versioned(o, path, SCHEMA)?;
        Some(Requirements {})
    }

    pub(crate) fn value(&self) -> Value {
        Out::new().put("schema", json!(SCHEMA)).done()
    }

    pub(crate) fn expressions(&self) -> Vec<&Expr> {
        Vec::new()
    }
}
