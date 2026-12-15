//! Small wrapper around Windows performance counters (PDH), the same numbers
//! Task Manager and Performance Monitor show. Counter paths are English, so
//! they work on any Windows language. Read-only.

#[cfg(windows)]
mod imp {
    use windows_sys::Win32::System::Performance::{
        PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
        PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA,
    };

    pub struct Query {
        query: PDH_HQUERY,
        counters: Vec<Option<PDH_HCOUNTER>>,
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    impl Query {
        pub fn open() -> Option<Self> {
            let mut query: PDH_HQUERY = std::ptr::null_mut();
            // SAFETY: valid out-pointer; closed in Drop.
            (unsafe { PdhOpenQueryW(std::ptr::null(), 0, &mut query) } == 0).then_some(Query { query, counters: vec![] })
        }

        /// Add a counter; returns its index. A counter that does not exist on
        /// this PC simply reads as empty.
        pub fn add(&mut self, path: &str) -> usize {
            let p = wide(path);
            let mut c: PDH_HCOUNTER = std::ptr::null_mut();
            // SAFETY: query is open, path is NUL-terminated.
            let ok = unsafe { PdhAddEnglishCounterW(self.query, p.as_ptr(), 0, &mut c) } == 0;
            self.counters.push(ok.then_some(c));
            self.counters.len() - 1
        }

        pub fn collect(&self) -> bool {
            // SAFETY: query is open until Drop.
            unsafe { PdhCollectQueryData(self.query) == 0 }
        }

        /// (instance name, value) of every instance of a counter.
        pub fn values(&self, idx: usize) -> Vec<(String, f64)> {
            let Some(Some(counter)) = self.counters.get(idx) else { return vec![] };
            // SAFETY: two-call pattern of PdhGetFormattedCounterArrayW with a buffer
            // of the size it asked for; names point into that same buffer.
            unsafe {
                let mut size = 0u32;
                let mut count = 0u32;
                let first = PdhGetFormattedCounterArrayW(*counter, PDH_FMT_DOUBLE, &mut size, &mut count, std::ptr::null_mut());
                if first != PDH_MORE_DATA || size == 0 {
                    return vec![];
                }
                let item = std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
                let mut buf: Vec<PDH_FMT_COUNTERVALUE_ITEM_W> =
                    (0..(size as usize).div_ceil(item)).map(|_| Default::default()).collect();
                if PdhGetFormattedCounterArrayW(*counter, PDH_FMT_DOUBLE, &mut size, &mut count, buf.as_mut_ptr()) != 0 {
                    return vec![];
                }
                buf.iter()
                    .take(count as usize)
                    .filter(|i| i.FmtValue.CStatus <= 1)
                    .map(|i| {
                        let mut name = String::new();
                        if !i.szName.is_null() {
                            let mut n = 0;
                            while *i.szName.add(n) != 0 {
                                n += 1;
                            }
                            name = String::from_utf16_lossy(std::slice::from_raw_parts(i.szName, n));
                        }
                        (name, i.FmtValue.Anonymous.doubleValue)
                    })
                    .collect()
            }
        }
    }

    impl Drop for Query {
        fn drop(&mut self) {
            // SAFETY: opened in `open`, closed only here.
            unsafe {
                PdhCloseQuery(self.query);
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub struct Query;
    impl Query {
        pub fn open() -> Option<Self> {
            None
        }
        pub fn add(&mut self, _: &str) -> usize {
            0
        }
        pub fn collect(&self) -> bool {
            false
        }
        pub fn values(&self, _: usize) -> Vec<(String, f64)> {
            vec![]
        }
    }
}

pub use imp::Query;

impl Query {
    /// The single value of a counter like `\Memory\Pages Input/sec` or `(_Total)`.
    pub fn first(&self, idx: usize) -> Option<f64> {
        self.values(idx).first().map(|v| v.1)
    }

    /// Sum over instances whose name starts with `prefix` (case-insensitive).
    pub fn sum_prefix(&self, idx: usize, prefix: &str) -> Option<f64> {
        let p = prefix.to_ascii_lowercase();
        let v: Vec<f64> = self
            .values(idx)
            .into_iter()
            .filter(|(n, _)| n.to_ascii_lowercase().starts_with(&p))
            .map(|(_, v)| v)
            .collect();
        (!v.is_empty()).then(|| v.iter().sum())
    }
}
