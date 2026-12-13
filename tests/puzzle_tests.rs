use numbersround::puzzle::max_reachable;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn max_reachable_handles_ones_optimally() {
        assert_eq!(max_reachable(&[]), 0);
        assert_eq!(max_reachable(&[1]), 1);
        assert_eq!(max_reachable(&[1, 1, 2, 2]), 9); // (2+1)*(2+1)
        assert_eq!(max_reachable(&[1, 1, 3, 4]), 24); // (1+1)*3*4
        assert_eq!(max_reachable(&[1, 1, 1, 2]), 6); // (2+1)*(1+1)
        assert_eq!(max_reachable(&[1, 1, 1, 1, 1]), 6); // (1+1+1)*(1+1)
        assert_eq!(max_reachable(&[1, 2, 3]), 9); // (2+1)*3
    }
}
