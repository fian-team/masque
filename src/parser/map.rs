use super::{expression::*, identifier::*, span::Span};

#[derive(PartialEq, Clone, Debug)]
pub struct Map {
    pub properties: Vec<(Identifier, Expression)>,
    /// `...base` entries, each with the number of `properties` written
    /// before it. Entries apply in source order and a later one wins, so
    /// `{ ...base, width: 4 }` overrides `base`'s width and
    /// `{ width: 4, ...base }` keeps `base`'s.
    pub spreads: Vec<(usize, Expression)>,
    pub span: Span,
}

impl Map {
    pub fn new() -> Map {
        Map {
            properties: Vec::new(),
            spreads: Vec::new(),
            span: Span::zero(),
        }
    }

    pub fn count(&self) -> usize {
        self.properties.len()
    }

    pub fn set(&mut self, identifier: Identifier, value: Expression) {
        self.properties.push((identifier, value));
    }

    /// A `...base` entry at the current position.
    pub fn spread(&mut self, base: Expression) {
        self.spreads.push((self.properties.len(), base));
    }

    /// Every value expression the literal holds, spreads included.
    pub fn values(&self) -> impl Iterator<Item = &Expression> {
        self.spreads
            .iter()
            .map(|(_, e)| e)
            .chain(self.properties.iter().map(|(_, e)| e))
    }
}
