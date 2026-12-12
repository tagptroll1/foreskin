//! How a splitter shares one item over its two outputs.

/// What a splitter does with an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// Half each; what one side cannot take goes to the other.
    Balance,
    /// This side (0 left, 1 right) first, the rest to the other.
    Prefer(usize),
    /// Only this side; the rest backs up.
    Only(usize),
}

/// How much of `flow` leaves by the left and by the right output when the sides can take `room`.
pub fn route(flow: f64, room: [f64; 2], how: Route) -> [f64; 2] {
    let flow = flow.max(0.0);
    match how {
        Route::Only(side) => {
            let mut out = [0.0; 2];
            out[side] = flow.min(room[side]);
            out
        }
        Route::Prefer(side) => {
            let mut out = [0.0; 2];
            out[side] = flow.min(room[side]);
            out[1 - side] = (flow - out[side]).min(room[1 - side]);
            out
        }
        Route::Balance => {
            let half = flow / 2.0;
            let mut out = [half.min(room[0]), half.min(room[1])];
            let mut rest = flow - out[0] - out[1];
            for (taken, room) in out.iter_mut().zip(room) {
                let more = rest.min(room - *taken).max(0.0);
                *taken += more;
                rest -= more;
            }
            out
        }
    }
}
