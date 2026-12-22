use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, RRF_RT_REG_SZ, RegCloseKey, RegEnumKeyExW, RegGetValueW,
    RegOpenKeyExW,
};
use windows::core::{HSTRING, PCWSTR, PWSTR, w};

const DISTRIBUTIONS: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Lxss");
const NAME: PCWSTR = w!("DistributionName");
const LONGEST_KEY_NAME: usize = 256;
const LONGEST_NAME: usize = 512;
const PREFIX_OF_HELPERS: &str = "docker-desktop";

pub fn installed() -> Vec<String> {
    let Some(distributions) = OpenKey::of_current_person(DISTRIBUTIONS) else {
        return Vec::new();
    };
    (0..)
        .map_while(|number| distributions.child(number))
        .filter_map(|child| distributions.text_in(&child))
        .filter(|name| !name.starts_with(PREFIX_OF_HELPERS))
        .collect()
}

struct OpenKey(HKEY);

impl OpenKey {
    fn of_current_person(path: PCWSTR) -> Option<Self> {
        let mut key = HKEY::default();
        let result =
            unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, path, None, KEY_READ, &raw mut key) };
        (result == ERROR_SUCCESS).then_some(Self(key))
    }

    fn child(&self, number: u32) -> Option<HSTRING> {
        let mut name = [0; LONGEST_KEY_NAME];
        let mut length = u32::try_from(name.len()).ok()?;
        let result = unsafe {
            RegEnumKeyExW(
                self.0,
                number,
                Some(PWSTR(name.as_mut_ptr())),
                &raw mut length,
                None,
                None,
                None,
                None,
            )
        };
        let name = name.get(..usize::try_from(length).ok()?)?;
        (result == ERROR_SUCCESS).then(|| HSTRING::from_wide(name))
    }

    fn text_in(&self, child: &HSTRING) -> Option<String> {
        let mut text = [0_u16; LONGEST_NAME];
        let mut size = u32::try_from(size_of_val(&text)).ok()?;
        let result = unsafe {
            RegGetValueW(
                self.0,
                child,
                NAME,
                RRF_RT_REG_SZ,
                None,
                Some(text.as_mut_ptr().cast()),
                Some(&raw mut size),
            )
        };
        let end = text.iter().position(|unit| *unit == 0)?;
        (result == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&text[..end]))
    }
}

impl Drop for OpenKey {
    fn drop(&mut self) {
        let _ = unsafe { RegCloseKey(self.0) };
    }
}
