#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordSettings {
    update_fields_on_open: bool,
}

impl WordSettings {
    pub(crate) const fn update_fields_on_open() -> Self {
        Self {
            update_fields_on_open: true,
        }
    }

    pub(crate) const fn updates_fields_on_open(self) -> bool {
        self.update_fields_on_open
    }
}
