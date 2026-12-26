//! Sift4 string similarity algorithm ported from BCUninstaller (KlocTools/Tools/Sift4.cs).
//! Original algorithm by Siderite.

/// Standard Sift4 simplest distance algorithm operating on Unicode scalar values.
pub fn simplest_distance(s1: &str, s2: &str, max_offset: usize) -> usize {
    let c1_chars: Vec<char> = s1.chars().collect();
    let c2_chars: Vec<char> = s2.chars().collect();

    let l1 = c1_chars.len();
    let l2 = c2_chars.len();

    if l1 == 0 {
        return l2;
    }
    if l2 == 0 {
        return l1;
    }

    let mut c1: isize = 0;
    let mut c2: isize = 0;
    let mut lcss: usize = 0;
    let mut local_cs: usize = 0;

    let il1 = l1 as isize;
    let il2 = l2 as isize;
    let max_off = max_offset as isize;

    while c1 < il1 && c2 < il2 {
        if c1_chars[c1 as usize] == c2_chars[c2 as usize] {
            local_cs += 1;
        } else {
            lcss += local_cs;
            local_cs = 0;
            if c1 != c2 {
                let m = c1.max(c2);
                c1 = m;
                c2 = m;
            }
            let mut i: isize = 0;
            while i < max_off && (c1 + i < il1 && c2 + i < il2) {
                if (c1 + i < il1) && c1_chars[(c1 + i) as usize] == c2_chars[c2 as usize] {
                    c1 += i - 1;
                    c2 -= 1;
                    break;
                }
                if (c2 + i < il2) && c1_chars[c1 as usize] == c2_chars[(c2 + i) as usize] {
                    c1 -= 1;
                    c2 += i - 1;
                    break;
                }
                i += 1;
            }
        }
        c1 += 1;
        c2 += 1;
    }

    lcss += local_cs;
    l1.max(l2).saturating_sub(lcss)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_strings_have_zero_distance() {
        assert_eq!(simplest_distance("firefox", "firefox", 1), 0);
        assert_eq!(simplest_distance("", "", 5), 0);
    }

    #[test]
    fn empty_string_returns_other_length() {
        assert_eq!(simplest_distance("", "abcde", 1), 5);
        assert_eq!(simplest_distance("abc", "", 1), 3);
    }

    #[test]
    fn single_char_diff_returns_one() {
        assert_eq!(simplest_distance("notepad++", "notepad+-", 1), 1);
    }

    #[test]
    fn completely_different_strings() {
        assert_eq!(simplest_distance("abcdef", "uvwxyz", 1), 6);
    }
}
