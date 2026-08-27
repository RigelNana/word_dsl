#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordSettings {
    update_fields_on_open: bool,
    even_and_odd_headers: bool,
}

impl WordSettings {
    pub(crate) const fn new(update_fields_on_open: bool, even_and_odd_headers: bool) -> Self {
        Self {
            update_fields_on_open,
            even_and_odd_headers,
        }
    }

    pub(crate) const fn updates_fields_on_open(self) -> bool {
        self.update_fields_on_open
    }

    pub(crate) const fn uses_even_and_odd_headers(self) -> bool {
        self.even_and_odd_headers
    }
}
