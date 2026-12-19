// The learning step is adapted from Chromium's GaussianTrainer, Copyright 2018 The Chromium Authors, BSD-3-Clause; see assets/licenses/rust-dependencies.txt.

use serde::{Deserialize, Serialize};

pub const KNOTS: [f64; 8] = [1., 5., 16., 39., 134., 245., 403., 837.];
pub const DEFAULT: [f64; 8] = [10., 17., 25., 40., 55., 70., 85., 100.];
const ADOPTION: f64 = 0.5;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Curve {
    anchor: [f64; 8],
    learned: [f64; 8],
}

fn interpolate(values: &[f64; 8], lux: f64) -> f64 {
    let x = lux.ln_1p();
    let knots = KNOTS.map(f64::ln_1p);
    if x <= knots[0] {
        return values[0];
    }
    for i in 1..knots.len() {
        if x <= knots[i] {
            let t = (x - knots[i - 1]) / (knots[i] - knots[i - 1]);
            return values[i - 1] + t * (values[i] - values[i - 1]);
        }
    }
    values[7]
}

impl Curve {
    pub fn anchored(lux: f64, percent: f64) -> Self {
        let d = interpolate(&DEFAULT, lux).min(95.0);
        let p = percent.clamp(1.0, 99.0);
        let gamma = ((p / 100.0).ln() / (d / 100.0).ln()).clamp(1.0 / 3.0, 3.0);
        let anchor = DEFAULT.map(|b| 100.0 * (b / 100.0).powf(gamma));
        Self {
            anchor,
            learned: anchor,
        }
    }

    pub fn percent(&self, lux: f64) -> f64 {
        interpolate(&self.learned, lux)
    }

    pub fn valid(&self) -> bool {
        [&self.anchor, &self.learned].iter().all(|values| {
            values
                .iter()
                .all(|&v| v.is_finite() && v > 0.0 && v <= 100.0)
                && values.windows(2).all(|pair| pair[0] <= pair[1])
        })
    }

    pub fn learn(&mut self, lux: f64, wanted: f64) -> bool {
        if !lux.is_finite() || lux < 0.0 || !wanted.is_finite() {
            return false;
        }
        let reference = interpolate(&self.anchor, lux);
        let low = (reference / 1.5).clamp(0.0, (reference - 40.0).max(0.0));
        let high = (reference * 1.5).clamp((reference + 40.0).min(100.0), 100.0);
        if wanted < low || wanted > high {
            return false;
        }
        let model = self.percent(lux);
        let target = model + (wanted - model) * ADOPTION;
        let bounded = target.clamp(model / 2.5, model * 2.5);
        let x = lux.ln_1p();
        let distances = KNOTS.map(|knot| (knot.ln_1p() - x).abs());
        let nearest = (0..KNOTS.len())
            .min_by(|&a, &b| distances[a].total_cmp(&distances[b]))
            .unwrap();

        for (value, dx) in self.learned.iter_mut().zip(distances) {
            *value += (bounded - model) * (-dx * dx).exp();
        }
        self.learned[nearest] = self.learned[nearest].clamp(1.0, 100.0);
        for i in nearest..KNOTS.len() - 1 {
            let r = self.anchor[i + 1] / self.anchor[i];
            let v = self.learned[i];
            self.learned[i + 1] = self.learned[i + 1]
                .clamp(v * r.powf(0.25), v * r)
                .min(100.0);
        }
        for i in (0..nearest).rev() {
            let r = self.anchor[i + 1] / self.anchor[i];
            let v = self.learned[i + 1];
            self.learned[i] = self.learned[i].clamp(v / r, v / r.powf(0.25)).max(1.0);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchoring_and_interpolation() {
        for (lux, wanted) in [(1., 15.), (16., 35.), (39., 60.), (403., 70.)] {
            let curve = Curve::anchored(lux, wanted);
            assert!(curve.valid());
            assert_eq!(curve.anchor, curve.learned);
            assert!((curve.percent(lux) - wanted).abs() < 1e-9);
        }
        let curve = Curve::anchored(39., 40.);
        let midpoint = ((16.0_f64.ln_1p() + 39.0_f64.ln_1p()) / 2.0).exp_m1();
        assert!((curve.percent(midpoint) - 32.5).abs() < 1e-9);
        assert_eq!(curve.percent(0.), 10.);
        assert_eq!(curve.percent(1000.), 100.);
    }

    #[test]
    fn repeated_learning_stays_monotonic() {
        let mut curve = Curve::anchored(39., 60.);
        for i in 0..1000 {
            let lux = ((i * 137) % 1000) as f64;
            let wanted = ((i * 53) % 101) as f64;
            curve.learn(lux, wanted);
            assert!(curve.valid());
            assert!(curve.learned.iter().all(|&v| v >= 1.0));
        }
    }

    #[test]
    fn learning_is_gradual_and_local() {
        let mut curve = Curve::anchored(39., 40.);
        let initial = curve.percent(39.);
        let distant = curve.percent(403.);
        let wanted = 55.;
        assert!(curve.learn(39., wanted));
        assert!((curve.percent(39.) - initial).abs() <= (wanted - initial).abs() / 2.0);
        assert!((curve.percent(403.) - distant).abs() < 0.1);
        for _ in 0..3 {
            assert!(curve.learn(39., wanted));
        }
        assert!((curve.percent(39.) - wanted).abs() <= (wanted - initial).abs() * 0.15);
    }

    #[test]
    fn rejects_extreme_sample() {
        let mut curve = Curve::anchored(39., 40.);
        let original = curve.clone();
        assert!(!curve.learn(39., 100.));
        assert_eq!(curve, original);
    }
}
