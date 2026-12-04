//! .NET's `List<T>.Sort` (introspective sort). The science pack comparer is not a total order,
//! so the result depends on the algorithm, and `slice::sort_by` may panic on such comparers.

const INSERTION_SORT_THRESHOLD: usize = 16;

pub(super) fn sort_by<T: Copy>(values: &mut [T], compare: impl Fn(T, T) -> i32) {
    if values.len() > 1 {
        let depth_limit = 2 * (values.len().ilog2() + 1);
        intro_sort(values, depth_limit, &compare);
    }
}

fn intro_sort<T: Copy>(values: &mut [T], mut depth_limit: u32, compare: &impl Fn(T, T) -> i32) {
    let mut size = values.len();
    while size > 1 {
        let part = &mut values[..size];
        if size <= INSERTION_SORT_THRESHOLD {
            match size {
                2 => swap_if_greater(part, 0, 1, compare),
                3 => {
                    swap_if_greater(part, 0, 1, compare);
                    swap_if_greater(part, 0, 2, compare);
                    swap_if_greater(part, 1, 2, compare);
                }
                _ => insertion_sort(part, compare),
            }
            return;
        }
        if depth_limit == 0 {
            heap_sort(part, compare);
            return;
        }
        depth_limit -= 1;
        let pivot = pick_pivot_and_partition(part, compare);
        intro_sort(&mut part[pivot + 1..], depth_limit, compare);
        size = pivot;
    }
}

fn swap_if_greater<T: Copy>(values: &mut [T], i: usize, j: usize, compare: &impl Fn(T, T) -> i32) {
    if compare(values[i], values[j]) > 0 {
        values.swap(i, j);
    }
}

fn pick_pivot_and_partition<T: Copy>(values: &mut [T], compare: &impl Fn(T, T) -> i32) -> usize {
    let high = values.len() - 1;
    let middle = high >> 1;
    swap_if_greater(values, 0, middle, compare);
    swap_if_greater(values, 0, high, compare);
    swap_if_greater(values, middle, high, compare);
    let pivot = values[middle];
    values.swap(middle, high - 1);
    let (mut left, mut right) = (0, high - 1);
    while left < right {
        // The bounds only matter for inconsistent comparers, where .NET throws.
        loop {
            left += 1;
            if left >= high || compare(values[left], pivot) >= 0 {
                break;
            }
        }
        loop {
            right = right.saturating_sub(1);
            if right == 0 || compare(pivot, values[right]) >= 0 {
                break;
            }
        }
        if left >= right {
            break;
        }
        values.swap(left, right);
    }
    let left = left.min(high - 1);
    if left != high - 1 {
        values.swap(left, high - 1);
    }
    left
}

fn insertion_sort<T: Copy>(values: &mut [T], compare: &impl Fn(T, T) -> i32) {
    for i in 1..values.len() {
        let value = values[i];
        let mut at = i;
        while at > 0 && compare(value, values[at - 1]) < 0 {
            values[at] = values[at - 1];
            at -= 1;
        }
        values[at] = value;
    }
}

fn heap_sort<T: Copy>(values: &mut [T], compare: &impl Fn(T, T) -> i32) {
    let count = values.len();
    for i in (1..=count / 2).rev() {
        down_heap(values, i, count, compare);
    }
    for end in (2..=count).rev() {
        values.swap(0, end - 1);
        down_heap(values, 1, end - 1, compare);
    }
}

/// `i` is one-based, as in the .NET source.
fn down_heap<T: Copy>(values: &mut [T], mut i: usize, count: usize, compare: &impl Fn(T, T) -> i32) {
    let value = values[i - 1];
    while i <= count / 2 {
        let mut child = 2 * i;
        if child < count && compare(values[child - 1], values[child]) < 0 {
            child += 1;
        }
        if compare(value, values[child - 1]) >= 0 {
            break;
        }
        values[i - 1] = values[child - 1];
        i = child;
    }
    values[i - 1] = value;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn by_value(a: u32, b: u32) -> i32 {
        a.cmp(&b) as i32
    }

    #[test]
    fn sorts_every_size_branch() {
        for len in [0, 1, 2, 3, 16, 17, 100, 1000] {
            let mut values: Vec<u32> = (0..len).map(|i| (i * 7919) % 1009).collect();
            let mut expected = values.clone();
            expected.sort_unstable();
            sort_by(&mut values, by_value);
            assert_eq!(values, expected, "{len}");
        }
    }

    #[test]
    fn heap_sort_sorts() {
        let mut values = vec![5, 1, 4, 1, 9, 0, 3];
        heap_sort(&mut values, &by_value);
        assert_eq!(values, [0, 1, 1, 3, 4, 5, 9]);
    }

    #[test]
    fn inconsistent_comparer_does_not_panic() {
        let mut values: Vec<u32> = (0..100).collect();
        sort_by(&mut values, |_, _| -1);
        sort_by(&mut values, |_, _| 1);
        values.sort_unstable();
        assert_eq!(values, (0..100).collect::<Vec<_>>());
    }
}
