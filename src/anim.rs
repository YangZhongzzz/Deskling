#[derive(Debug, Clone, Copy)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng { state: seed.max(1) }
    }

    /// xorshift64* — deterministic, dependency-free.
    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        (x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32) as u32
    }

    pub fn next_f32(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / (1u32 << 24) as f32
    }
}

pub fn next_idle_interval(rng: &mut Rng) -> f32 {
    4.0 + rng.next_f32() * 8.0
}

pub fn clamp_scales(scale_x: f32, scale_y: f32) -> (f32, f32) {
    (scale_x.clamp(0.75, 1.30), scale_y.clamp(0.75, 1.30))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rng_deterministic_and_interval_in_range() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        assert_eq!(a.next_u32(), b.next_u32());
        for _ in 0..100 {
            let t = next_idle_interval(&mut a);
            assert!((4.0..=12.0).contains(&t));
        }
    }

    #[test]
    fn clamp_scales_bounds() {
        assert_eq!(clamp_scales(0.0, 99.0), (0.75, 1.30));
        assert_eq!(clamp_scales(1.0, 1.0), (1.0, 1.0));
    }
}
