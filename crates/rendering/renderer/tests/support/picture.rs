//! Reads rendered PNGs.

pub struct Picture {
    pub width: u32,
    pub height: u32,
    pixels: Vec<[u8; 4]>,
}

impl Picture {
    pub fn decode(png: &[u8]) -> Self {
        let mut reader = png::Decoder::new(std::io::Cursor::new(png)).read_info().expect("a valid PNG header");
        let mut bytes = vec![0; reader.output_buffer_size().expect("the picture fits in memory")];
        let info = reader.next_frame(&mut bytes).expect("valid PNG data");
        assert_eq!((info.color_type, info.bit_depth), (png::ColorType::Rgba, png::BitDepth::Eight));
        Self { width: info.width, height: info.height, pixels: bytes.as_chunks().0.to_vec() }
    }

    pub fn at(&self, x: u32, y: u32) -> [u8; 4] {
        self.pixels[(y * self.width + x) as usize]
    }

    /// The share of pixels that differ from another picture of the same size.
    pub fn difference(&self, other: &Self) -> f64 {
        self.difference_beyond(0, other)
    }

    /// The share of pixels that differ by more than `tolerance` in one of their channels.
    pub fn difference_beyond(&self, tolerance: u8, other: &Self) -> f64 {
        assert_eq!((self.width, self.height), (other.width, other.height));
        let differs = |(a, b): &(&[u8; 4], &[u8; 4])| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > tolerance);
        let different = self.pixels.iter().zip(&other.pixels).filter(differs).count();
        different as f64 / self.pixels.len() as f64
    }
}
