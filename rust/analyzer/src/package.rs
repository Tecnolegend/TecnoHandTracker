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
}
