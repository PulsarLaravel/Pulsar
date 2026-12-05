use std::sync::Arc;

use laravel::db::Builder;

use crate::field::Field;

type LensQuery<M, U> = Arc<dyn Fn(&U, Builder<M>) -> Builder<M> + Send + Sync>;

pub struct Lens<M, U> {
    pub(crate) key: &'static str,
    pub(crate) label: &'static str,
    pub(crate) query: LensQuery<M, U>,
    pub(crate) fields: Option<Vec<Field<M, U>>>,
}

impl<M, U> Lens<M, U> {
    pub fn new(
        key: &'static str,
        label: &'static str,
        query: impl Fn(&U, Builder<M>) -> Builder<M> + Send + Sync + 'static,
    ) -> Self {
        Self {
            key,
            label,
            query: Arc::new(query),
            fields: None,
        }
    }

    pub fn fields(mut self, fields: Vec<Field<M, U>>) -> Self {
        self.fields = Some(fields);

        self
    }
}
