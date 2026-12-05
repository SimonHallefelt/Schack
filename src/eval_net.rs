// Neural network position evaluation.
//
// The weights are trained by src/AI/train_model.ipynb and exported to src/AI/models/eval.txt,
// which is embedded into the binary at compile time.
// Inputs (769): one input per (piece type, square), feature = piece_index * 64 + square,
// piece order wP wN wB wR wQ wK bP bN bB bR bQ bK, square = row * 8 + col,
// plus one input that is 1 when white is to move. The output is a logit for "white wins".

use std::sync::OnceLock;

const EVAL_MODEL: &str = include_str!("AI/models/eval.txt");

struct Layer {
    n_in: usize,
    n_out: usize,
    weights: Vec<f32>, // row major [out][in], except the first layer which is stored [in][out]
    bias: Vec<f32>,
}

pub struct EvalNet {
    layers: Vec<Layer>,
}

impl EvalNet {
    // the network shipped with the program
    pub fn get() -> &'static EvalNet {
        static NET: OnceLock<EvalNet> = OnceLock::new();
        NET.get_or_init(|| EvalNet::parse(EVAL_MODEL).expect("invalid evaluation model in src/AI/models/eval.txt"))
    }

    fn parse(text: &str) -> Result<EvalNet, String> {
        let mut tokens = text.split_whitespace();
        let mut next = |what: &str| tokens.next().ok_or(format!("file ended while reading {}", what));

        if next("header")? != "schack-eval" {
            return Err("not a schack-eval file".to_string());
        }
        let version: u32 = next("version")?.parse().map_err(|_| "bad version")?;
        if version != 1 {
            return Err(format!("unsupported version {}", version));
        }
        let n_layers: usize = next("layer count")?.parse().map_err(|_| "bad layer count")?;

        let mut layers = Vec::new();
        for l in 0..n_layers {
            let n_in: usize = next("layer size")?.parse().map_err(|_| "bad layer size")?;
            let n_out: usize = next("layer size")?.parse().map_err(|_| "bad layer size")?;
            let mut weights = Vec::with_capacity(n_in * n_out);
            for _ in 0..n_in * n_out {
                weights.push(next("weights")?.parse::<f32>().map_err(|_| "bad weight")?);
            }
            let mut bias = Vec::with_capacity(n_out);
            for _ in 0..n_out {
                bias.push(next("bias")?.parse::<f32>().map_err(|_| "bad bias")?);
            }
            if l == 0 {
                // transpose so the inputs that are 1 can be added as one contiguous slice each
                let mut t = vec![0.0; n_in * n_out];
                for o in 0..n_out {
                    for i in 0..n_in {
                        t[i * n_out + o] = weights[o * n_in + i];
                    }
                }
                weights = t;
            } else if n_in != layers.last().map(|p: &Layer| p.n_out).unwrap_or(0) {
                return Err(format!("layer {} expects {} inputs", l, n_in));
            }
            layers.push(Layer { n_in, n_out, weights, bias });
        }
        if layers.is_empty() || layers[0].n_in != 769 || layers.last().unwrap().n_out != 1 {
            return Err("network must have 769 inputs and 1 output".to_string());
        }
        Ok(EvalNet { layers })
    }

    // probability (0..1) that white wins.
    // planes: one bitboard per piece in the order wP wN wB wR wQ wK bP bN bB bR bQ bK,
    // bit = row * 8 + col
    pub fn evaluate(&self, planes: &[u64; 12], white_to_move: bool) -> f32 {
        let first = &self.layers[0];
        let mut x = first.bias.clone();

        let mut add_feature = |f: usize| {
            let w = &first.weights[f * first.n_out..(f + 1) * first.n_out];
            for (xo, wo) in x.iter_mut().zip(w) {
                *xo += wo;
            }
        };
        for (p, &plane) in planes.iter().enumerate() {
            let mut bits = plane;
            while bits != 0 {
                let sq = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                add_feature(p * 64 + sq);
            }
        }
        if white_to_move {
            add_feature(768);
        }

        for layer in &self.layers[1..] {
            let mut y = layer.bias.clone();
            for (o, yo) in y.iter_mut().enumerate() {
                let row = &layer.weights[o * layer.n_in..(o + 1) * layer.n_in];
                for (wi, xi) in row.iter().zip(&x) {
                    *yo += wi * xi.max(0.0); // ReLU of the previous layer
                }
            }
            x = y;
        }
        1.0 / (1.0 + (-x[0]).exp())
    }

    // probability (0..1) that white wins for a board in the game's format. `turn` is 1 when white is to move.
    pub fn evaluate_board(&self, board: &Vec<Vec<i8>>, turn: i8) -> f32 {
        let mut planes = [0u64; 12];
        for i in 0..8 {
            for j in 0..8 {
                let p = board[i][j];
                if p == 0 || p.abs() > 6 {
                    continue;
                }
                let index = if p > 0 { p - 1 } else { -p + 5 } as usize;
                planes[index] |= 1 << (i * 8 + j);
            }
        }
        self.evaluate(&planes, turn == 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn start_position() -> [u64; 12] {
        [
            0xFF00, 0x42, 0x24, 0x81, 0x8, 0x10,
            0xFF << 48, 0x42 << 56, 0x24 << 56, 0x81 << 56, 0x8 << 56, 0x10 << 56,
        ]
    }

    #[test]
    fn prefers_the_side_with_more_material() {
        let net = EvalNet::get();
        let start = net.evaluate(&start_position(), true);

        let mut no_black_queen = start_position();
        no_black_queen[10] = 0;
        let mut no_white_queen = start_position();
        no_white_queen[4] = 0;

        let b = net.evaluate(&no_black_queen, true);
        let w = net.evaluate(&no_white_queen, true);
        println!("start {start}, black without queen {b}, white without queen {w}");
        assert!(b > start && start > w);
    }
}
