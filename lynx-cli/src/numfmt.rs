//! Форматирование чисел для вывода.

/// Число с пробелами между тысячами: `2598960` → `2 598 960`.
pub fn group(n: u64) -> String {
    let digits = n.to_string().into_bytes();
    digits
        .rchunks(3)
        .rev()
        .map(|chunk| std::str::from_utf8(chunk).unwrap_or_default())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::group;

    #[test]
    fn groups_thousands() {
        assert_eq!(group(0), "0");
        assert_eq!(group(7), "7");
        assert_eq!(group(999), "999");
        assert_eq!(group(1_000), "1 000");
        assert_eq!(group(12_345), "12 345");
        assert_eq!(group(2_598_960), "2 598 960");
        assert_eq!(group(133_784_560), "133 784 560");
        assert_eq!(group(u64::MAX), "18 446 744 073 709 551 615");
    }
}
