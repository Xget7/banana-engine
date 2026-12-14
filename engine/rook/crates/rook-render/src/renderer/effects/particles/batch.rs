//! Particle keys are in depth order. Pure additive particles output zero
//! coverage and never write depth, so only within an uninterrupted additive
//! span can we group by image. As with any reordered floating point sum,
//! low bits can differ on the render target.
pub(super) fn group_additive<K: Ord>(
    order: &mut [(f32, u32, u32)],
    texture: &[K],
    additive: impl Fn(usize) -> bool,
) {
    if texture.len() < 2 || texture.iter().all(|t| t == &texture[0]) {
        return;
    }
    for span in order.split_mut(|&(_, e, _)| !additive(e as usize)) {
        let key = |e: u32| &texture[e as usize];
        if !span.is_sorted_by(|a, b| key(a.1) <= key(b.1)) {
            span.sort_by(|a, b| key(a.1).cmp(key(b.1)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::group_additive;

    #[test]
    fn interleaved_sparks_share_two_draws() {
        let mut order: Vec<_> = (0..4096).map(|i| ((4096 - i) as f32, i % 2, i)).collect();
        group_additive(&mut order, &[0, 1], |_| true);
        assert_eq!(order.chunk_by(|a, b| a.1 == b.1).count(), 2);
        for (i, item) in order.iter().enumerate() {
            assert_eq!(item.2 as usize, (i % 2048) * 2 + i / 2048);
        }
    }

    #[test]
    fn smoke_is_a_barrier_even_when_it_uses_the_same_image() {
        let mut order = [0, 1, 0, 2, 1, 0, 1].map(|e| (0., e, 0));
        group_additive(&mut order, &[1, 0, 1], |e| e != 2);
        assert_eq!(order.map(|p| p.1), [1, 0, 0, 2, 1, 1, 0]);
        let old = order;
        group_additive(&mut order, &[1, 0, 1], |_| false);
        assert_eq!(order, old);
    }
}
