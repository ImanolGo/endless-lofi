//! Controls for offline listening comparisons. Apps use the stock settings.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PitchSource {
    SampleDrift,
    Detune,
    BassSlide,
    Scoop,
    Vibrato,
    Chorus,
    Azimuth,
    Wow,
    EchoWobble,
    EchoGlide,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Movement {
    #[default]
    Stock,
    Straight,
    Only(PitchSource),
    Without(PitchSource),
    /// A fixed +3 cents on every pitched voice, with the other controls straight.
    CoherentDetune,
}

impl Movement {
    pub(crate) fn enabled(self, source: PitchSource) -> bool {
        match self {
            Self::Stock => true,
            Self::Straight | Self::CoherentDetune => false,
            Self::Only(one) => one == source,
            Self::Without(one) => one != source,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PitchObservation {
    pub id: u64,
    pub frame: u64,
    pub age_frames: i64,
    pub ratio: f32,
    pub source_samples_per_frame: Option<f64>,
}

#[derive(Clone, Copy, Debug)]
pub struct DelayObservation {
    pub frame: u64,
    pub track_frame: u64,
    /// Delay in output frames for each wet tap. An inactive chorus or azimuth is absent.
    pub keys_chorus: Option<[f32; 2]>,
    pub pad_chorus: Option<[f32; 2]>,
    pub azimuth: Option<f32>,
    pub wow: f32,
    pub echo: f32,
}
