use image::{DynamicImage, GrayImage, RgbImage, imageops};

const REACH: f32 = 3.0;

struct Taps {
    first: usize,
    weights: Vec<f32>,
}

pub fn resize(image: DynamicImage, width: u32, height: u32) -> DynamicImage {
    let (from_width, from_height) = (image.width() as usize, image.height() as usize);

    match image {
        DynamicImage::ImageRgb8(photo) => {
            let pixels = shrink::<3>(
                photo.as_raw(),
                (from_width, from_height),
                (width as usize, height as usize),
            );

            RgbImage::from_raw(width, height, pixels).map_or(DynamicImage::ImageRgb8(photo), DynamicImage::ImageRgb8)
        }
        DynamicImage::ImageLuma8(photo) => {
            let pixels = shrink::<1>(
                photo.as_raw(),
                (from_width, from_height),
                (width as usize, height as usize),
            );

            GrayImage::from_raw(width, height, pixels).map_or(DynamicImage::ImageLuma8(photo), DynamicImage::ImageLuma8)
        }
        image => image.resize_exact(width, height, imageops::FilterType::Lanczos3),
    }
}

fn shrink<const CHANNELS: usize>(source: &[u8], from: (usize, usize), to: (usize, usize)) -> Vec<u8> {
    let columns = taps(from.0, to.0);
    let rows = taps(from.1, to.1);
    let held = rows.iter().map(|taps| taps.weights.len()).max().unwrap_or(1);
    let stride = to.0 * CHANNELS;
    let mut window = vec![0.0_f32; held * stride];
    let mut sum = vec![0.0_f32; stride];
    let mut next_row = 0;
    let mut output = Vec::with_capacity(to.1 * stride);

    for taps in &rows {
        next_row = next_row.max(taps.first);
        while next_row < taps.first + taps.weights.len() {
            let row = &source[next_row * from.0 * CHANNELS..(next_row + 1) * from.0 * CHANNELS];
            let slot = (next_row % held) * stride;
            shrink_row::<CHANNELS>(row, &columns, &mut window[slot..slot + stride]);
            next_row += 1;
        }

        sum.fill(0.0);
        for (offset, weight) in taps.weights.iter().enumerate() {
            let slot = ((taps.first + offset) % held) * stride;
            for (total, value) in sum.iter_mut().zip(&window[slot..slot + stride]) {
                *total += value * weight;
            }
        }
        output.extend(sum.iter().map(|value| value.round().clamp(0.0, 255.0) as u8));
    }

    output
}

fn shrink_row<const CHANNELS: usize>(row: &[u8], columns: &[Taps], output: &mut [f32]) {
    for (taps, pixel) in columns.iter().zip(output.as_chunks_mut::<CHANNELS>().0) {
        let mut sum = [0.0_f32; CHANNELS];
        let (source, _) = row[taps.first * CHANNELS..].as_chunks::<CHANNELS>();

        for (weight, from) in taps.weights.iter().zip(source) {
            for (total, value) in sum.iter_mut().zip(from) {
                *total += f32::from(*value) * weight;
            }
        }
        *pixel = sum;
    }
}

fn taps(from: usize, to: usize) -> Vec<Taps> {
    let ratio = from as f32 / to as f32;
    let scale = ratio.max(1.0);

    (0..to)
        .map(|position| {
            let centre = (position as f32 + 0.5) * ratio;
            let first = ((centre - REACH * scale).floor().max(0.0) as usize).min(from - 1);
            let last = ((centre + REACH * scale).ceil() as usize).clamp(first + 1, from);
            let mut weights: Vec<f32> = (first..last)
                .map(|index| lanczos((index as f32 + 0.5 - centre) / scale))
                .collect();
            let total: f32 = weights.iter().sum();
            weights.iter_mut().for_each(|weight| *weight /= total);

            Taps { first, weights }
        })
        .collect()
}

fn lanczos(distance: f32) -> f32 {
    if distance.abs() >= REACH {
        0.0
    } else {
        sinc(distance) * sinc(distance / REACH)
    }
}

fn sinc(value: f32) -> f32 {
    if value == 0.0 {
        return 1.0;
    }
    let angle = value * std::f32::consts::PI;

    angle.sin() / angle
}
