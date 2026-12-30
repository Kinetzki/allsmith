//! Writes DXF files as other programs do, with only what a test is about.

/// Tags in one line, such as `0 POINT|10 5.0|20 3.0`.
pub fn tags(short: &str) -> String {
    let tags = short.split('|').map(|tag| tag.trim().split_once(' ').expect("a code and a value"));
    tags.map(|(code, value)| format!("{code}\n{value}\n")).collect()
}

#[derive(Default, Clone)]
pub struct Drawing {
    pub header: String,
    pub layers: String,
    pub blocks: String,
    pub entities: String,
}

impl Drawing {
    /// Each of the entities is a line of tags.
    pub fn of(entities: &[&str]) -> Self {
        Self::default().with(entities)
    }

    pub fn with(mut self, entities: &[&str]) -> Self {
        self.entities.extend(entities.iter().map(|entity| tags(entity)));
        self
    }

    pub fn in_unit(mut self, code: u8) -> Self {
        self.header = tags(&format!("9 $ACADVER|1 AC1015|9 $INSUNITS|70 {code}|9 $EXTMIN|10 1e+20|20 1e+20"));
        self
    }

    pub fn layer(mut self, name: &str, color: i32, flags: u8) -> Self {
        self.layers.push_str(&tags(&format!("0 LAYER|2 {name}|70 {flags}|62 {color}|6 CONTINUOUS")));
        self
    }

    pub fn block(self, name: &str, entities: &[&str]) -> Self {
        self.block_around(name, [0.0; 2], entities)
    }

    pub fn block_around(mut self, name: &str, [x, y]: [f64; 2], entities: &[&str]) -> Self {
        self.blocks.push_str(&tags(&format!("0 BLOCK|8 0|2 {name}|70 0|10 {x}|20 {y}|3 {name}")));
        self.blocks.extend(entities.iter().map(|entity| tags(entity)));
        self.blocks.push_str(&tags("0 ENDBLK|8 0"));
        self
    }

    pub fn bytes(&self) -> Vec<u8> {
        let tables = format!("{}{}{}", tags("0 TABLE|2 LAYER|70 1"), self.layers, tags("0 ENDTAB"));
        let sections =
            [("HEADER", &self.header), ("TABLES", &tables), ("BLOCKS", &self.blocks), ("ENTITIES", &self.entities)];
        let sections = sections.map(|(name, content)| format!("0\nSECTION\n2\n{name}\n{content}0\nENDSEC\n"));
        format!("{}0\nEOF\n", sections.concat()).into_bytes()
    }
}
