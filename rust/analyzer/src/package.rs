//! Reads MediaPipe's model file: a zip file whose content is stored as it is, without compression.

const DIRECTORY_END: u32 = 0x0605_4b50;
const DIRECTORY_ENTRY: u32 = 0x0201_4b50;
const LOCAL_ENTRY: u32 = 0x0403_4b50;

fn number<const N: usize>(bytes: &[u8], at: usize) -> Option<usize> {
    let bytes = bytes.get(at..at.checked_add(N)?)?;
    Some(bytes.iter().rev().fold(0, |n, b| n << 8 | usize::from(*b)))
}

/// The file called `name`.
pub fn file<'a>(package: &'a [u8], name: &str) -> Option<&'a [u8]> {
    let is = |at: usize, mark: u32| number::<4>(package, at) == Some(mark as usize);
    let end = (0..package.len().saturating_sub(21))
        .rev()
        .take(1 << 16)
        .find(|at| is(*at, DIRECTORY_END))?;
    let files = number::<2>(package, end + 10)?;
    let mut at = number::<4>(package, end + 16)?;
    for _ in 0..files {
        if !is(at, DIRECTORY_ENTRY) {
            return None;
        }
        let length = |field: usize| number::<2>(package, at + field);
        let (named, extra, comment) = (length(28)?, length(30)?, length(32)?);
        if package.get(at + 46..at + 46 + named)? == name.as_bytes() {
            let is_stored = length(10)? == 0;
            let size = number::<4>(package, at + 24)?;
            let local = number::<4>(package, at + 42)?;
            if !is_stored || !is(local, LOCAL_ENTRY) {
                return None;
            }
            let skip = 30 + number::<2>(package, local + 26)? + number::<2>(package, local + 28)?;
            return package.get(local + skip..(local + skip).checked_add(size)?);
        }
        at += 46 + named + extra + comment;
    }
    None
}

/// Side of the square picture that a TensorFlow Lite model takes, read from its file.
pub fn picture_side(model: &[u8]) -> Option<usize> {
    let number = |at: usize| Some(u32::from_le_bytes(*model.get(at..)?.first_chunk()?) as usize);
    let follow = |at: usize| at.checked_add(number(at)?);
    // A table starts with the way back to the list of where its fields are.
    let field = |table: usize, n: usize| {
        let back = number(table)? as u32 as i32;
        let list = usize::try_from(i64::try_from(table).ok()? - i64::from(back)).ok()?;
        let short = |at: usize| Some(u16::from_le_bytes(*model.get(at..)?.first_chunk()?) as usize);
        let entry = 4 + 2 * n;
        let offset = if entry < short(list)? {
            short(list + entry)?
        } else {
            0
        };
        if offset == 0 {
            None
        } else {
            follow(table + offset)
        }
    };
    let item = |list: usize, n: usize| (n < number(list)?).then_some(list + 4 + 4 * n);
    let graph = follow(item(field(follow(0)?, 2)?, 0)?)?;
    let input = number(item(field(graph, 1)?, 0)?)?;
    let shape = field(follow(item(field(graph, 0)?, input)?)?, 0)?;
    let side = |n: usize| number(item(shape, n)?);
    (side(1)? == side(2)? && (32..=512).contains(&side(1)?)).then_some(side(1)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PACKAGE: &[u8] = include_bytes!("../../../app/src/main/assets/hand_landmarker.task");

    #[test]
    fn finds_both_models() {
        for (name, size) in [
            ("hand_detector.tflite", 2_339_878),
            ("hand_landmarks_detector.tflite", 5_478_949),
        ] {
            let model = file(PACKAGE, name).unwrap();
            assert_eq!(model.len(), size);
            assert_eq!(&model[4..8], b"TFL3");
        }
        assert_eq!(file(PACKAGE, "other"), None);
    }

    #[test]
    fn broken_files_are_no_problem() {
        let name = "hand_landmarks_detector.tflite";
        for bytes in [
            &[][..],
            &PACKAGE[..5000],
            &PACKAGE[..PACKAGE.len() - 30],
            &PACKAGE[7_000_000..],
        ] {
            assert_eq!(file(bytes, name), None);
        }
    }

    #[test]
    fn models_tell_their_picture_size() {
        let compact = include_bytes!("../../../app/src/main/assets/hand_points_compact.tflite");
        assert!(matches!(picture_side(compact), Some(160 | 224)));
        for (name, side) in [
            ("hand_detector.tflite", 192),
            ("hand_landmarks_detector.tflite", 224),
        ] {
            let model = file(PACKAGE, name).unwrap();
            assert_eq!(picture_side(model), Some(side));
            for end in [0, 3, 40, 2000] {
                assert_eq!(picture_side(&model[..end]), None);
            }
        }
    }
}
