//! Errors SDK models.
use super::{Model, Models};

fn error_event_receipt() -> Model {
    let mut model = Model::named("ErrorEventReceipt");
    model.required("$id", "string", "ID of the accepted event.", "", "fc6d8c0c43fc4630ad850bc2a5e1e3b4");
    model
}

pub fn register_errors_models(models: &mut Models) {
    models.insert("errorEventReceipt".into(), error_event_receipt());
}
