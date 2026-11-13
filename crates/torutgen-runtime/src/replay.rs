use super::*;
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputFrame {
    pub tick: u64,
    pub input: InputState,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Replay {
    pub source_sha256: String,
    pub ticks: u64,
    pub frames: Vec<InputFrame>,
    pub expected_state_sha256: String,
}
impl Runtime {
    pub fn state_hash(&self) -> Result<String> {
        Ok(torutgen_assets::hash(&serde_json::to_vec(&(
            self.scene()?,
            &self.game,
            &self.states,
        ))?))
    }
    pub fn replay_record(&self) -> Result<Replay> {
        Ok(Replay {
            source_sha256: torutgen_assets::hash(&serde_json::to_vec(
                self.source.as_ref().context("RUNTIME_STOPPED")?.as_ref(),
            )?),
            ticks: self.tick,
            frames: self.recording.clone(),
            expected_state_sha256: self.state_hash()?,
        })
    }
    pub fn verify_replay(
        source: &Scene,
        assets: Arc<AssetLibrary>,
        record: &Replay,
    ) -> Result<Runtime> {
        ensure!(
            record.source_sha256 == torutgen_assets::hash(&serde_json::to_vec(source)?),
            "REPLAY_SOURCE_CONFLICT"
        );
        ensure!(
            record.ticks <= 100000 && record.frames.len() <= 10000,
            "REPLAY_LIMIT"
        );
        ensure!(
            record.frames.windows(2).all(|w| w[0].tick < w[1].tick)
                && record.frames.iter().all(|f| f.tick < record.ticks),
            "REPLAY_ORDER: frame ticks must increase before end"
        );
        for frame in &record.frames {
            frame.input.validate()?;
        }
        let mut runtime = Self::default();
        runtime.set_assets(assets)?;
        let id = runtime.start(source)?;
        runtime.pause(id)?;
        let mut index = 0;
        for tick in 0..record.ticks {
            if let Some(frame) = record.frames.get(index).filter(|f| f.tick == tick) {
                runtime.set_input(id, frame.input)?;
                index += 1;
            }
            runtime.step(id, 1)?;
            ensure!(runtime.tick == tick + 1, "REPLAY_ENDED_EARLY");
        }
        ensure!(
            runtime.state_hash()? == record.expected_state_sha256,
            "REPLAY_DIVERGED"
        );
        Ok(runtime)
    }
}
