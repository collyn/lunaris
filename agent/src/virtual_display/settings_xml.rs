//! The Virtual Display Driver's `vdd_settings.xml` (it reads it from the
//! folder named in HKLM\SOFTWARE\MikeTheTech\VirtualDisplayDriver, VDDPATH,
//! each time its device starts): one monitor whose modes are the stream's
//! first, then common sizes so Windows' Display settings offer them too.

use super::Mode;

/// Sizes offered beside the stream's.
const COMMON: [(u32, u32); 6] = [(1920, 1080), (2560, 1440), (3840, 2160), (1280, 720), (1600, 900), (1366, 768)];

/// `gpu`: the name of the adapter the driver renders on (the one of the main
/// monitor, where the agent captures and encodes); None lets the driver
/// pick (it takes the card with the most memory, which on a computer with
/// two cards may be one whose picture Desktop Duplication sees black).
pub fn render(mode: Mode, gpu: Option<&str>) -> String {
    let mut rates = vec![mode.fps];
    if mode.fps != 60 {
        rates.push(60);
    }
    let mut sizes = vec![(mode.width, mode.height)];
    for size in COMMON {
        if !sizes.contains(&size) {
            sizes.push(size);
        }
    }
    let mut xml = String::from("<?xml version='1.0' encoding='utf-8'?>\n<!-- Written by Lunaris for its virtual screen; changed each time it is turned on. -->\n<vdd_settings>\n");
    xml.push_str("    <monitors>\n        <count>1</count>\n    </monitors>\n");
    let gpu = gpu.map(|g| g.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")).unwrap_or_else(|| "default".into());
    xml.push_str(&format!("    <gpu>\n        <friendlyname>{gpu}</friendlyname>\n    </gpu>\n"));
    xml.push_str("    <global>\n");
    for rate in &rates {
        xml.push_str(&format!("        <g_refresh_rate>{rate}</g_refresh_rate>\n"));
    }
    xml.push_str("    </global>\n    <resolutions>\n");
    for (w, h) in sizes {
        xml.push_str(&format!(
            "        <resolution>\n            <width>{w}</width>\n            <height>{h}</height>\n            <refresh_rate>{}</refresh_rate>\n        </resolution>\n",
            mode.fps
        ));
    }
    xml.push_str("    </resolutions>\n");
    xml.push_str("    <logging>\n        <SendLogsThroughPipe>false</SendLogsThroughPipe>\n        <logging>false</logging>\n        <debuglogging>false</debuglogging>\n    </logging>\n");
    xml.push_str("    <colour>\n        <SDR10bit>false</SDR10bit>\n        <HDRPlus>false</HDRPlus>\n        <ColourFormat>RGB</ColourFormat>\n    </colour>\n");
    xml.push_str("    <cursor>\n        <HardwareCursor>true</HardwareCursor>\n        <CursorMaxX>128</CursorMaxX>\n        <CursorMaxY>128</CursorMaxY>\n        <AlphaCursorSupport>true</AlphaCursorSupport>\n        <XorCursorSupportLevel>2</XorCursorSupportLevel>\n    </cursor>\n");
    xml.push_str("    <edid>\n        <CustomEdid>false</CustomEdid>\n        <CustomDisplayId>false</CustomDisplayId>\n        <PreventSpoof>false</PreventSpoof>\n        <EdidCeaOverride>false</EdidCeaOverride>\n    </edid>\n");
    xml.push_str("</vdd_settings>\n");
    xml
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stream_s_mode_comes_first() {
        let xml = render(Mode { width: 3440, height: 1440, fps: 100 }, None);
        let first = xml.find("<width>3440</width>").unwrap();
        assert!(first < xml.find("<width>1920</width>").unwrap());
        assert!(xml.contains("<g_refresh_rate>100</g_refresh_rate>"));
        assert!(xml.contains("<g_refresh_rate>60</g_refresh_rate>"));
        assert!(xml.contains("<count>1</count>"));
        assert!(xml.contains("<SendLogsThroughPipe>false</SendLogsThroughPipe>"));
        assert!(xml.contains("<friendlyname>default</friendlyname>"));
    }

    #[test]
    fn it_renders_on_the_main_monitor_s_card() {
        let xml = render(Mode { width: 1920, height: 1080, fps: 60 }, Some("AMD Radeon RX 6600 XT"));
        assert!(xml.contains("<friendlyname>AMD Radeon RX 6600 XT</friendlyname>"));
        let xml = render(Mode { width: 1920, height: 1080, fps: 60 }, Some("A&B <x>"));
        assert!(xml.contains("<friendlyname>A&amp;B &lt;x&gt;</friendlyname>"));
    }

    #[test]
    fn a_common_size_is_not_listed_twice() {
        let xml = render(Mode { width: 1920, height: 1080, fps: 60 }, None);
        assert_eq!(xml.matches("<width>1920</width>").count(), 1);
        assert_eq!(xml.matches("<g_refresh_rate>").count(), 1);
    }
}
