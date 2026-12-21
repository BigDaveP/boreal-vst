//! The rack: empty at this step (its units arrive with their functions).

use super::Scene;

pub fn paint(scene: &Scene) {
    scene.object("rack").body();
}
