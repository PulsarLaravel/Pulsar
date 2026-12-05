use serde_json::{Map, Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    String,
    Integer,
    Number,
    Boolean,
    Date,
}

#[derive(Clone, Debug)]
pub(crate) struct Property {
    pub name: &'static str,
    pub kind: Kind,
    pub description: &'static str,
    pub required: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Object {
    pub(crate) properties: Vec<Property>,
}

pub fn object() -> Object {
    Object::default()
}

impl Object {
    fn property(mut self, name: &'static str, kind: Kind, description: &'static str) -> Self {
        self.properties.push(Property {
            name,
            kind,
            description,
            required: true,
        });
        self
    }

    pub fn string(self, name: &'static str, description: &'static str) -> Self {
        self.property(name, Kind::String, description)
    }

    pub fn integer(self, name: &'static str, description: &'static str) -> Self {
        self.property(name, Kind::Integer, description)
    }

    pub fn number(self, name: &'static str, description: &'static str) -> Self {
        self.property(name, Kind::Number, description)
    }

    pub fn boolean(self, name: &'static str, description: &'static str) -> Self {
        self.property(name, Kind::Boolean, description)
    }

    pub fn date(self, name: &'static str, description: &'static str) -> Self {
        self.property(name, Kind::Date, description)
    }

    pub fn optional(mut self) -> Self {
        if let Some(last) = self.properties.last_mut() {
            last.required = false;
        }
        self
    }

    pub(crate) fn to_value(&self) -> Value {
        let mut properties = Map::new();
        let mut required = Vec::new();
        for property in &self.properties {
            let mut schema = match property.kind {
                Kind::String => json!({ "type": "string" }),
                Kind::Integer => json!({ "type": "integer" }),
                Kind::Number => json!({ "type": "number" }),
                Kind::Boolean => json!({ "type": "boolean" }),
                Kind::Date => json!({ "type": "string", "format": "date" }),
            };
            if !property.description.is_empty() {
                schema["description"] = json!(property.description);
            }
            properties.insert(property.name.to_owned(), schema);
            if property.required {
                required.push(property.name.to_owned());
            }
        }

        crate::tools::object_schema(properties, required)
    }
}
