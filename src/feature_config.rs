use mod_api::{DatapackValue, FeatureContext};

pub(crate) fn text<'a>(context: &'a dyn FeatureContext, field: &str) -> Option<&'a str> {
    match context.config().get(field)? {
        DatapackValue::Text(text) => Some(text.as_str()),
        _ => None,
    }
}
