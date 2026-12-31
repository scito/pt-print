// SPDX-License-Identifier: GPL-3.0-only
//! In-process CLI tests of `-w`: rendering text, Markdown, images and marks into a PNG file
//! (FR-OUT-01, FR-OUT-02, FR-TXT-03..05, FR-MD, FR-IMG-03), messages and exit codes.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::path::Path;

use common::{CliRunner, Outcome};
use pt_print_render::Bitmap;
use pt_print_render::testing::assert_golden;

/// Runs `--force-tape-width 76 -w <dir>/out.png <args>` (12 mm tape at 180 dpi).
fn write(runner: &CliRunner, dir: &Path, args: &[&str]) -> Outcome {
    let out = dir.join("out.png");
    let out = out.to_str().unwrap();
    runner.invoke(
        ["--force-tape-width", "76", "-w", out]
            .iter()
            .chain(args)
            .copied(),
    )
}

fn read_label(dir: &Path) -> Bitmap {
    Bitmap::from_png(&std::fs::read(dir.join("out.png")).expect("PNG written")).unwrap()
}

#[test]
fn fr_out_02_text_label() {
    let dir = tempfile::tempdir().unwrap();
    let outcome = write(&CliRunner::new(), dir.path(), &["-t", "Hallo"]);
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (0, ""),
        "{outcome:?}"
    );
    let label = read_label(dir.path());
    assert_eq!(label.height(), 76);
    let mm = f64::from(label.width()) / 180.0 * 25.4;
    let file = dir.path().join("out.png");
    assert_eq!(
        outcome.stdout.lines().last().unwrap(),
        format!("printing '{}' requires {mm:.1} mm of tape", file.display())
    );
    assert!(
        outcome.stdout.starts_with("choosing font size="),
        "{outcome:?}"
    );
    // the same rendering as the render test of one line
    assert_golden("fr-txt-05-1-lines", &label);
}

#[test]
fn fr_out_02_one_bit_png_with_180_dpi() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(write(&CliRunner::new(), dir.path(), &["-p", "8px"]).code, 0);
    let bytes = std::fs::read(dir.path().join("out.png")).unwrap();
    // IHDR: bit depth 1, colour type 3 (palette)
    assert_eq!((bytes[24], bytes[25]), (1, 3));
    let phys = bytes
        .windows(4)
        .position(|w| w == b"pHYs")
        .expect("pHYs chunk");
    assert_eq!(&bytes[phys + 4..phys + 8], 7087u32.to_be_bytes());
}

#[test]
fn fr_out_01_jobs_in_order_with_middlemark() {
    let dir = tempfile::tempdir().unwrap();
    let outcome = write(
        &CliRunner::new(),
        dir.path(),
        &["-M", "-c", "-t", "Mid", "-p", "10px", "-c"],
    );
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert_golden("fr-mrk-03-compose-middlemark", &read_label(dir.path()));
}

#[test]
fn fr_txt_04_fixed_font_size_messages() {
    let dir = tempfile::tempdir().unwrap();
    let outcome = write(
        &CliRunner::new(),
        dir.path(),
        &[
            "--font",
            "Roboto:bold:italic",
            "--font-size",
            "20",
            "-t",
            "Fix",
        ],
    );
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert!(
        outcome.stdout.starts_with("setting font size=20\n"),
        "{outcome:?}"
    );
    assert_golden("fr-txt-04-fixed-bold-italic", &read_label(dir.path()));
}

#[test]
fn fr_txt_04_font_size_with_decimals() {
    // M9.11, Q-129: a fixed size with a decimal comma is shown with a point
    let dir = tempfile::tempdir().unwrap();
    let outcome = write(
        &CliRunner::new(),
        dir.path(),
        &["--font-size", "8,5", "-t", "x"],
    );
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert!(
        outcome.stdout.starts_with("setting font size=8.5\n"),
        "{outcome:?}"
    );
}

#[test]
fn fr_txt_04_automatic_size_to_a_tenth() {
    // M9.11, Q-129: whole points as the C version (29), then tenths
    let dir = tempfile::tempdir().unwrap();
    let outcome = write(&CliRunner::new(), dir.path(), &["-t", "Hxg"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    let size = outcome
        .stdout
        .lines()
        .find_map(|line| line.strip_prefix("choosing font size="))
        .expect("choosing font size");
    assert!(size.starts_with("29"), "{size}");
}

#[test]
fn fr_txt_01_more_than_four_lines() {
    // M11.1, Q-135: five lines on 76 px fit at a smaller size
    let dir = tempfile::tempdir().unwrap();
    let outcome = write(&CliRunner::new(), dir.path(), &["-t", r"1\n2\n3\n4\n5"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert_eq!(read_label(dir.path()).height(), 76);
}

#[test]
fn fr_txt_04_lines_do_not_fit() {
    // M11.1, Q-135: a clearer message than `could not estimate needed font size`
    let dir = tempfile::tempdir().unwrap();
    let lines = vec!["x"; 20].join(r"\n");
    let outcome = write(&CliRunner::new(), dir.path(), &["-t", &lines]);
    assert_eq!(outcome.code, 1);
    assert_eq!(
        outcome.stderr,
        "20 lines do not fit on a tape of 76 px\ncould not render text\n"
    );
    let outcome = write(&CliRunner::new(), dir.path(), &["-m", "-t", &lines]);
    assert_eq!(
        outcome.stderr,
        "20 lines do not fit on a tape of 76 px\ncould not render text\n"
    );
}

#[test]
fn fr_txt_04_too_large() {
    let dir = tempfile::tempdir().unwrap();
    let outcome = write(
        &CliRunner::new(),
        dir.path(),
        &["--font-size", "144", "-t", "x"],
    );
    assert_eq!(outcome.code, 1);
    assert_eq!(
        outcome.stderr,
        "Font size 144 too large for 1 lines\ncould not render text\n"
    );
    assert!(!dir.path().join("out.png").exists());
}

#[test]
fn fr_txt_03_unknown_font() {
    let dir = tempfile::tempdir().unwrap();
    let outcome = write(
        &CliRunner::new(),
        dir.path(),
        &["--font", "Comic Sans", "-t", "x"],
    );
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (1, "font 'Comic Sans' not found\n")
    );
}

#[test]
fn fr_txt_03_auto_returns_to_the_built_in_font() {
    // Q-222: `auto` is the default, replaces the configuration file and an earlier --font
    let dir = tempfile::tempdir().unwrap();
    let label = |runner: &CliRunner, args: &[&str]| {
        let outcome = write(runner, dir.path(), args);
        assert_eq!(outcome.code, 0, "{outcome:?}");
        // no installed font is used
        assert!(!outcome.stdout.contains("using font file"), "{outcome:?}");
        read_label(dir.path())
    };
    let plain = CliRunner::new();
    let default = label(&plain, &["--debug", "-t", "Hg"]);
    assert_eq!(
        label(&plain, &["--debug", "--font", "auto", "-t", "Hg"]),
        default
    );
    let bold = label(&plain, &["--debug", "--font", "auto:bold", "-t", "Hg"]);
    assert_ne!(bold, default);
    // Markdown: the faces are those of Roboto and Roboto Mono, the same files in the test fonts
    for text in ["**Hg**", "`Hg`", "**`Hg`**"] {
        let auto = label(&plain, &["--debug", "-m", "-t", text]);
        let by_name = ["--font", "Roboto", "--code-font", "Roboto Mono"];
        let named = write(
            &plain,
            dir.path(),
            &[&by_name[..], &["-m", "-t", text]].concat(),
        );
        assert_eq!(named.code, 0, "{named:?}");
        assert_eq!(read_label(dir.path()), auto, "{text}");
        let given = ["--debug", "-m", "--code-font", "auto", "-t", text];
        assert_eq!(label(&plain, &given), auto, "{text}");
    }

    let config = dir.path().join("config.toml");
    std::fs::write(&config, "font = \"/no/such.ttf\"\n").unwrap();
    let file = config.to_str().unwrap();
    assert_eq!(
        label(
            &plain,
            &["--debug", "--config", file, "--font", "auto", "-t", "Hg"]
        ),
        default
    );
    std::fs::write(&config, "font = \"auto:bold\"\n").unwrap();
    assert_eq!(
        label(&plain, &["--debug", "--config", file, "-t", "Hg"]),
        bold
    );

    let several = CliRunner::new().multi_label();
    assert_eq!(
        label(
            &several,
            &[
                "--debug",
                "--font",
                "auto:bold",
                "--font",
                "auto",
                "-t",
                "Hg"
            ]
        ),
        default
    );
}

#[test]
fn fr_txt_03_debug_names_the_font_file() {
    let dir = tempfile::tempdir().unwrap();
    let outcome = write(
        &CliRunner::new(),
        dir.path(),
        &["--debug", "--font", "Roboto", "-t", "x"],
    );
    assert!(
        outcome
            .stdout
            .lines()
            .any(|line| line.starts_with("using font file '")
                && line.ends_with("Roboto-Regular.ttf'")),
        "{outcome:?}"
    );
}

#[test]
fn fr_img_03_image_from_stdin() {
    let dir = tempfile::tempdir().unwrap();
    // an image that fits the tape comes back unchanged
    let golden = std::fs::read(pt_print_render::testing::golden_path("fr-img-02-scaled")).unwrap();
    let outcome = write(&CliRunner::new().stdin(golden), dir.path(), &["-i", "-"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert_golden("fr-img-02-scaled", &read_label(dir.path()));
}

#[test]
fn fr_img_03_missing_image() {
    let dir = tempfile::tempdir().unwrap();
    let outcome = write(&CliRunner::new(), dir.path(), &["-i", "/no/such.png"]);
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (1, "failed to load image file\n")
    );
}

#[test]
fn fr_cli_01_positional_png_renders_like_capital_i() {
    let dir = tempfile::tempdir().unwrap();
    // 100 px high: scaled down to the 76 px tape like -I (Q-73).
    let mut image = Bitmap::new(30, 100);
    for i in 0..30 {
        image.set(i, i * 3, true);
    }
    let path = dir.path().join("Tall.PNG");
    std::fs::write(&path, image.to_png().unwrap()).unwrap();
    let path = path.to_str().unwrap();

    let outcome = write(&CliRunner::new(), dir.path(), &["-I", path, "-t", "x"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    let expected = read_label(dir.path());
    assert_eq!(expected.height(), 76);
    let outcome = write(&CliRunner::new(), dir.path(), &[path, "x"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert_eq!(read_label(dir.path()), expected);
}

#[test]
fn fr_cli_01_positional_png_missing_is_a_load_error() {
    let dir = tempfile::tempdir().unwrap();
    let outcome = write(&CliRunner::new(), dir.path(), &["/no/such.png"]);
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (1, "failed to load image file\n")
    );
}

#[test]
fn q_91_config_align_until_the_first_a() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");
    std::fs::write(&config, "align = \"right\"\n").unwrap();
    let block = r"Lang\nx";
    let render = |runner: &CliRunner, args: &[&str]| {
        let outcome = write(runner, dir.path(), args);
        assert_eq!(outcome.code, 0, "{outcome:?}");
        read_label(dir.path())
    };
    let plain = CliRunner::new().multi_label();
    let expected = render(&plain, &["-a", "r", block, "-a", "c", block]);
    // From the configuration: right until -a c.
    let configured = CliRunner::new().multi_label().config_path(&config);
    assert_eq!(render(&configured, &[block, "-a", "c", block]), expected);
    // Without -a and configuration: left.
    assert_ne!(render(&plain, &[block, "-a", "c", block]), expected);
}

#[test]
fn fr_txt_07_config_until_the_first_option() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");
    std::fs::write(
        &config,
        "valign = \"top\"\nline-distribution = \"stack\"\nline-gap = \"2px\"\n",
    )
    .unwrap();
    let block = r"Hxg\nAbc";
    let render = |runner: &CliRunner, args: &[&str]| {
        let outcome = write(runner, dir.path(), args);
        assert_eq!(outcome.code, 0, "{outcome:?}");
        read_label(dir.path())
    };
    let plain = CliRunner::new().multi_label();
    let expected = render(
        &plain,
        &[
            "--valign",
            "top",
            "--line-distribution",
            "stack",
            "--line-gap",
            "2px",
            block,
            "--valign",
            "bottom",
            block,
        ],
    );
    let configured = CliRunner::new().multi_label().config_path(&config);
    assert_eq!(
        render(&configured, &[block, "--valign", "bottom", block]),
        expected
    );
    assert_ne!(
        render(&plain, &[block, "--valign", "bottom", block]),
        expected
    );
}

#[test]
fn fr_txt_07_stack_and_valign() {
    // the ink rows of a two-line block: stack keeps the lines together, --valign moves them
    let dir = tempfile::tempdir().unwrap();
    let rows = |args: &[&str]| {
        let mut all = vec!["--line-distribution", "stack"];
        all.extend_from_slice(args);
        all.push(r"Hxg\nAbc");
        let outcome = write(&CliRunner::new(), dir.path(), &all);
        assert_eq!(outcome.code, 0, "{outcome:?}");
        let label = read_label(dir.path());
        let ink: Vec<u32> = (0..label.height())
            .filter(|&y| (0..label.width()).any(|x| label.get(x, y)))
            .collect();
        (ink[0], label.height() - 1 - ink[ink.len() - 1])
    };
    let (top, bottom) = rows(&["--valign", "top"]);
    assert_eq!(top, 0);
    assert!(bottom > 4, "{bottom}");
    let (top, bottom) = rows(&["--valign", "bottom"]);
    assert_eq!(bottom, 0);
    assert!(top > 4, "{top}");
    let (top, bottom) = rows(&[]);
    assert!(top.abs_diff(bottom) <= 1, "{top} {bottom}");
}

#[test]
fn fr_txt_07_vbox_cap() {
    let dir = tempfile::tempdir().unwrap();
    // with --font-size the ink must fit the tape (Q-128)
    let outcome = write(
        &CliRunner::new(),
        dir.path(),
        &["--vbox", "cap", "--font-size", "30", "gÄ"],
    );
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (
            1,
            "Font size 30 too large for 1 lines\ncould not render text\n"
        )
    );
    // automatic: larger than with ink, and the ink stays on the tape
    let size = |args: &[&str]| {
        let outcome = write(&CliRunner::new(), dir.path(), args);
        assert_eq!(outcome.code, 0, "{outcome:?}");
        outcome
            .stdout
            .lines()
            .find_map(|line| line.strip_prefix("choosing font size="))
            .unwrap()
            .parse::<f64>()
            .unwrap()
    };
    assert!(size(&["--vbox", "cap", "HHH"]) > size(&["HHH"]));
    let label = read_label(dir.path());
    assert_eq!(label.height(), 76);
}

#[test]
fn fr_txt_06_ligatures_option_and_config_key() {
    // Q-202: the option for the whole label, the key until the first option
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");
    std::fs::write(&config, "ligatures = \"all\"\n").unwrap();
    let render = |runner: &CliRunner, args: &[&str]| {
        let outcome = write(runner, dir.path(), args);
        assert_eq!(outcome.code, 0, "{outcome:?}");
        read_label(dir.path())
    };
    let standard = render(&CliRunner::new(), &["Stoff"]);
    let all = render(&CliRunner::new(), &["Stoff", "--ligatures", "all"]);
    assert_ne!(standard, all);
    let with_config = || CliRunner::new().config_path(&config);
    assert_eq!(render(&with_config(), &["Stoff"]), all);
    assert_eq!(
        render(&with_config(), &["--ligatures", "standard", "Stoff"]),
        standard
    );
}

#[test]
fn fr_ext_18_direction_option_and_config_key() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");
    std::fs::write(&config, "direction = \"rtl\"\n").unwrap();
    let render = |runner: &CliRunner, args: &[&str]| {
        let outcome = write(runner, dir.path(), args);
        assert_eq!(outcome.code, 0, "{outcome:?}");
        read_label(dir.path())
    };
    let text = "021 5555";
    let auto = render(&CliRunner::new(), &[text]);
    let rtl = render(&CliRunner::new(), &[text, "--direction", "r"]);
    assert_ne!(auto, rtl);
    let with_config = || CliRunner::new().config_path(&config);
    assert_eq!(render(&with_config(), &[text]), rtl);
    assert_eq!(render(&with_config(), &["--direction", "auto", text]), auto);
    let invalid = write(
        &CliRunner::new(),
        dir.path(),
        &["--direction", "left", text],
    );
    assert_eq!(invalid.code, 1);
    assert!(
        invalid
            .stderr
            .contains("invalid value for --direction: 'left'"),
        "{invalid:?}"
    );
}

#[test]
fn fr_ext_18_messages() {
    let dir = tempfile::tempdir().unwrap();
    let run = |args: &[&str]| write(&CliRunner::new(), dir.path(), args);
    let markdown = run(&["-m", "-f", "سلام"]);
    assert_eq!(markdown.code, 1);
    let message = "right-to-left text 'سلام' is not supported with --markdown";
    assert!(markdown.stderr.contains(message), "{markdown:?}");
    let font = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fonts-rtl/NotoSansHebrew-Regular.ttf"
    );
    let points = run(&["--font", font, "שָׁלוֹם"]);
    assert_eq!(points.code, 0, "{points:?}");
    let message = "warning: vowel points in 'שָׁלוֹם' may be misplaced";
    assert!(points.stdout.contains(message), "{points:?}");
}

#[test]
fn fr_txt_07_vbox_config_key() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");
    std::fs::write(&config, "vbox = \"measure\"\n").unwrap();
    let render = |runner: &CliRunner, args: &[&str]| {
        let outcome = write(runner, dir.path(), args);
        assert_eq!(outcome.code, 0, "{outcome:?}");
        read_label(dir.path())
    };
    let expected = render(
        &CliRunner::new().multi_label(),
        &["--vbox", "measure", "aaa", "--vbox", "ink", "aaa"],
    );
    assert_eq!(
        render(
            &CliRunner::new().multi_label().config_path(&config),
            &["aaa", "--vbox", "ink", "aaa"]
        ),
        expected
    );
}

#[test]
fn fr_lay_02_max_len_messages() {
    // M11.7, Q-144 (2): error with the first line; with -f a warning and the text clipped
    let dir = tempfile::tempdir().unwrap();
    let outcome = write(
        &CliRunner::new(),
        dir.path(),
        &["--max-length", "5", "Rack 3 Port 12", "-n", "x"],
    );
    assert_eq!(outcome.code, 1, "{outcome:?}");
    assert!(
        outcome.stderr.contains(
            "text 'Rack 3 Port 12' is longer than --max-length: 8.9 mm (63 px), --max-length 5.0 mm \
             (35 px)\n"
        ),
        "{outcome:?}"
    );
    let outcome = write(
        &CliRunner::new(),
        dir.path(),
        &["-f", "--max-length", "35px", "Rack 3 Port 12"],
    );
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert!(
        outcome.stdout.contains(
            "warning: text 'Rack 3 Port 12' is longer than --max-length: 8.9 mm (63 px), --max-length \
             4.9 mm (35 px), clipped\n"
        ),
        "{outcome:?}"
    );
    assert_eq!(read_label(dir.path()).width(), 35);
}

#[test]
fn fr_lay_05_wrap_config_key_and_messages() {
    // M11.9: the key applies before the first -W/--no-wrap; V16 also from the file; the
    // message for a long word, with -f a warning
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");
    std::fs::write(&config, "wrap = true\nmax-length = 30\n").unwrap();
    let render = |runner: &CliRunner, args: &[&str]| {
        let outcome = write(runner, dir.path(), args);
        assert_eq!(outcome.code, 0, "{outcome:?}");
        read_label(dir.path())
    };
    let text = "Server Rack Room 3";
    assert_eq!(
        render(&CliRunner::new().config_path(&config), &[text]),
        render(&CliRunner::new(), &["-W", "--max-length", "30", text])
    );
    let outcome = write(
        &CliRunner::new(),
        dir.path(),
        &["-W", "--max-length", "10", "Hi Kommunikationsverteiler 3"],
    );
    assert_eq!(outcome.code, 1, "{outcome:?}");
    assert!(
        outcome.stderr.contains(
            "word 'Kommunikationsverteiler' is longer than --max-length: 15.7 mm (111 px), \
             --max-length 10.0 mm (71 px)\n"
        ),
        "{outcome:?}"
    );
    let outcome = write(
        &CliRunner::new(),
        dir.path(),
        &[
            "-f",
            "-W",
            "--max-length",
            "10",
            "Hi Kommunikationsverteiler 3",
        ],
    );
    assert!(
        outcome
            .stdout
            .contains("warning: word 'Kommunikationsverteiler' is longer than --max-length: 15.7 mm (111 px), --max-length 10.0 mm (71 px), clipped\n"),
        "{outcome:?}"
    );
    std::fs::write(&config, "wrap = true\n").unwrap();
    let outcome = write(&CliRunner::new().config_path(&config), dir.path(), &["x"]);
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (
            1,
            "pt-print: Option --wrap requires --max-length or --fixed-length: Invalid argument\n"
        )
    );
}

#[test]
fn fr_lay_08_flag_config_keys_and_messages() {
    // M11.11: the keys apply before the first option and are no error alone (V19); the angle key
    // is ignored for -F (V34 only from the command line); too long with and without -f
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");
    std::fs::write(
        &config,
        "flag = true\nmax-length = 50\ncable-diameter = 4\nfold-marks = false\nangle = 180\n",
    )
    .unwrap();
    let render = |runner: &CliRunner, args: &[&str]| {
        let outcome = write(runner, dir.path(), args);
        assert_eq!(outcome.code, 0, "{outcome:?}");
        read_label(dir.path())
    };
    assert_eq!(
        render(&CliRunner::new().config_path(&config), &["Rack"]),
        render(
            &CliRunner::new(),
            &[
                "-F",
                "--max-length",
                "50",
                "--cable-diameter",
                "4",
                "--no-fold-marks",
                "Rack"
            ]
        )
    );
    std::fs::write(&config, "cable-diameter = 4\nfold-marks = false\n").unwrap();
    render(&CliRunner::new().config_path(&config), &["Rack"]);
    let outcome = write(
        &CliRunner::new(),
        dir.path(),
        &[
            "-F",
            "--max-length",
            "20",
            "--font-size",
            "12",
            "Kommunikation",
        ],
    );
    assert_eq!(outcome.code, 1, "{outcome:?}");
    assert!(
        outcome
            .stderr
            .starts_with("text 'Kommunikation' is longer than half of the flag: "),
        "{outcome:?}"
    );
    let outcome = write(
        &CliRunner::new(),
        dir.path(),
        &[
            "-f",
            "-F",
            "--max-length",
            "20",
            "--font-size",
            "12",
            "Kommunikation",
        ],
    );
    assert!(
        outcome
            .stdout
            .contains("warning: text 'Kommunikation' is longer than half of the flag: ")
            && outcome.stdout.contains("), clipped\n"),
        "{outcome:?}"
    );
    assert_eq!(read_label(dir.path()).width(), 142);
    std::fs::write(&config, "flag = true\n").unwrap();
    let outcome = write(&CliRunner::new().config_path(&config), dir.path(), &["x"]);
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (
            1,
            "pt-print: Option --flag requires --max-length or --fixed-length: Invalid argument\n"
        )
    );
}

#[test]
fn fr_lay_06_text_without_ink_prints_nothing() {
    // Q-248: as without -r no label and no file; --fixed-length is blank tape of this length
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out.png");
    let run = |args: &[&str]| {
        let outcome = write(&CliRunner::new(), dir.path(), args);
        assert_eq!((outcome.code, outcome.stderr.as_str()), (0, ""), "{args:?}");
        outcome.stdout
    };
    for args in [
        &[" "][..],
        &["-r", " "],
        &["-r", ""],
        &["-r", "--max-length", "30", " "],
        &["--rotate-repeat", "--max-length", "30", " "],
    ] {
        assert!(!run(args).contains("requires"), "{args:?}");
        assert!(!out.exists(), "{args:?}");
    }
    run(&["-r", "--fixed-length", "30", " "]);
    let label = read_label(dir.path());
    assert_eq!((label.width(), label.count_black()), (213, 0));
}

/// Q-251: as with `-r`, also with several columns, whose gap has a width but no ink.
#[test]
fn fr_lay_09_text_without_ink_prints_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out.png");
    let run = |args: &[&str]| {
        let outcome = write(
            &CliRunner::new(),
            dir.path(),
            &[&["--vertical"], args].concat(),
        );
        assert_eq!((outcome.code, outcome.stderr.as_str()), (0, ""), "{args:?}");
        outcome.stdout
    };
    let columns = ["-t", " ", "-n", "  "];
    for options in [
        &[][..],
        &["--column-gap", "1"],
        // wider than the tape
        &["--column-gap", "20"],
        &["--column-gap", "20", "-s", "20"],
        &["--column-gap", "1", "--angle", "270"],
        &["--column-gap", "1", "--max-length", "30"],
        &["--column-gap", "1", "-H"],
    ] {
        for text in [&columns[..], &["-t", "", "-n", ""], &["-t", " "]] {
            let stdout = run(&[options, text].concat());
            assert!(!stdout.contains("requires"), "{options:?} {text:?}");
            assert!(!out.exists(), "{options:?} {text:?}");
            if !options.contains(&"-s") {
                assert_eq!(stdout, "choosing font size=4\n", "{options:?} {text:?}");
            }
        }
        let length = if options.contains(&"-H") { 425 } else { 213 };
        if !options.contains(&"--max-length") {
            run(&[options, &["--fixed-length", "30"], &columns].concat());
            let label = read_label(dir.path());
            assert_eq!((label.width(), label.count_black()), (length, 0));
            std::fs::remove_file(&out).unwrap();
        }
    }
}

#[test]
fn fr_lay_06_rotate_config_keys_and_messages() {
    // M11.10: the keys apply before the first option; the key angle alone is no error (V33);
    // V16 also from the file; too long with and without -f
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");
    std::fs::write(&config, "rotate = true\nangle = 270\n").unwrap();
    let render = |runner: &CliRunner, args: &[&str]| {
        let outcome = write(runner, dir.path(), args);
        assert_eq!(outcome.code, 0, "{outcome:?}");
        read_label(dir.path())
    };
    assert_eq!(
        render(&CliRunner::new().config_path(&config), &["Rack"]),
        render(&CliRunner::new(), &["-r", "--angle", "-90", "Rack"])
    );
    std::fs::write(&config, "angle = 180\n").unwrap();
    assert_eq!(
        render(&CliRunner::new().config_path(&config), &["Rack"]),
        render(&CliRunner::new(), &["Rack"])
    );
    let outcome = write(
        &CliRunner::new(),
        dir.path(),
        &[
            "-r",
            "--max-length",
            "3",
            "Rack",
            "-n",
            "3",
            "-n",
            "Port",
            "-n",
            "12",
        ],
    );
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (
            1,
            "text 'Rack' is longer than --max-length: 6.2 mm (44 px), --max-length 3.0 mm (21 px)\n\
             could not render text\n"
        )
    );
    let outcome = write(
        &CliRunner::new(),
        dir.path(),
        &[
            "-f",
            "-r",
            "--max-length",
            "3",
            "Rack",
            "-n",
            "3",
            "-n",
            "Port",
            "-n",
            "12",
        ],
    );
    assert!(
        outcome.stdout.contains(
            "warning: text 'Rack' is longer than --max-length: 6.2 mm (44 px), --max-length 3.0 mm \
             (21 px), clipped\n"
        ),
        "{outcome:?}"
    );
    assert_eq!(read_label(dir.path()).width(), 21);
    std::fs::write(&config, "rotate-repeat = true\n").unwrap();
    let outcome = write(&CliRunner::new().config_path(&config), dir.path(), &["x"]);
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (
            1,
            "pt-print: Option --rotate-repeat requires --max-length or --fixed-length: Invalid argument\n"
        )
    );
    std::fs::write(&config, "angle = 45\n").unwrap();
    let outcome = write(&CliRunner::new().config_path(&config), dir.path(), &["x"]);
    assert_eq!(outcome.code, 1, "{outcome:?}");
}

#[test]
fn fr_lay_09_vertical_config_keys() {
    // M12.4: the keys apply until the first option; an -m of the file needs --no-markdown
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");
    let size = |runner: &CliRunner, args: &[&str]| {
        let outcome = write(runner, dir.path(), &[&["--font-size", "9"], args].concat());
        assert_eq!(outcome.code, 0, "{outcome:?}");
        read_label(dir.path()).width()
    };
    let text = ["Vertikal", "-n", "0123"];
    let option = size(&CliRunner::new(), &[&["--vertical"], &text[..]].concat());
    std::fs::write(&config, "vertical = true\ncolumn-gap = \"4px\"\n").unwrap();
    let runner = CliRunner::new().config_path(&config);
    assert_eq!(size(&runner, &text), option);
    assert_ne!(
        size(&runner, &[&["--no-vertical"], &text[..]].concat()),
        option
    );
    std::fs::write(&config, "markdown = true\n").unwrap();
    let outcome = write(&runner, dir.path(), &["--vertical", "x"]);
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (
            1,
            "pt-print: Option --vertical can't be combined with --markdown: Invalid argument\n"
        )
    );
    let args = [&["--vertical", "--no-markdown"], &text[..]].concat();
    assert_eq!(size(&runner, &args), option);
    // V38 also from the file
    std::fs::write(&config, "vertical = true\nangle = 180\n").unwrap();
    let outcome = write(&runner, dir.path(), &["x"]);
    assert_eq!(outcome.code, 1, "{outcome:?}");
    assert!(
        outcome.stderr.contains("requires --angle 90 or 270"),
        "{outcome:?}"
    );
}

/// Q-250: a word that is too long names half of the flag, as a text does.
#[test]
fn fr_lay_08_too_long_names_half_of_the_flag() {
    let dir = tempfile::tempdir().unwrap();
    let text = "text 'Kommunikation' is longer than half of the flag: ";
    let word = "word 'Kommunikation' is longer than half of the flag: ";
    let (half, high) = ("half 7.8 mm (55 px)", "half 7.7 mm (109 px)");
    for (options, start, half) in [
        (&["--max-length", "20"][..], text, half),
        (&["--fixed-length", "20"], text, half),
        (&["--max-length", "20", "-H"], text, high),
        (&["--max-length", "20", "-W"], word, half),
        (&["--fixed-length", "20", "-W"], word, half),
        (&["--fixed-length", "20", "-W", "-H"], word, high),
    ] {
        let args = [&["-F", "-s", "14"], options, &["Kommunikation"]].concat();
        let outcome = write(&CliRunner::new(), dir.path(), &args);
        assert_eq!(outcome.code, 1, "{options:?} {outcome:?}");
        assert!(outcome.stderr.starts_with(start), "{options:?} {outcome:?}");
        let end = format!("), {half}\n");
        assert!(outcome.stderr.contains(&end), "{options:?} {outcome:?}");
        let outcome = write(
            &CliRunner::new(),
            dir.path(),
            &[&["-f"], &args[..]].concat(),
        );
        assert_eq!(outcome.code, 0, "{options:?} {outcome:?}");
        let warning = outcome.stdout.lines().find(|line| line.contains("warning"));
        let warning = warning.unwrap();
        assert!(warning.starts_with(&format!("warning: {start}")));
        assert!(warning.ends_with(&format!("), {half}, clipped")));
    }
}

/// With `-r` the length of the unrotated block counts, named in dots of the label.
#[test]
fn fr_lay_08_rotated_text_longer_than_half_of_the_flag() {
    let dir = tempfile::tempdir().unwrap();
    let lines = ["-t", "a", "-n", "b", "-n", "c", "-n", "d"];
    for (options, half) in [
        (&["--max-length", "20"][..], "half 7.8 mm (55 px)"),
        (&["--fixed-length", "20"], "half 7.8 mm (55 px)"),
        (&["--fixed-length", "20", "-H"], "half 7.7 mm (109 px)"),
    ] {
        let args = [&["-F", "-r", "-s", "12"], options, &lines].concat();
        let start = "text 'a' is longer than half of the flag: ";
        let outcome = write(&CliRunner::new(), dir.path(), &args);
        assert_eq!(outcome.code, 1, "{options:?} {outcome:?}");
        assert!(outcome.stderr.starts_with(start), "{options:?} {outcome:?}");
        assert!(outcome.stderr.contains(&format!("), {half}\n")));
        let outcome = write(
            &CliRunner::new(),
            dir.path(),
            &[&["-f"], &args[..]].concat(),
        );
        assert_eq!(outcome.code, 0, "{options:?} {outcome:?}");
        assert!(outcome.stdout.contains(&format!("warning: {start}")));
        assert!(outcome.stdout.contains(&format!("), {half}, clipped\n")));
    }
}

/// Upside down one copy is at most as long as the length; the message names the option given.
#[test]
fn fr_lay_07_too_long_names_the_option() {
    let dir = tempfile::tempdir().unwrap();
    let repeat = ["--rotate-repeat", "--angle", "180", "-s", "30"];
    for option in ["--max-length", "--fixed-length"] {
        let args = [&repeat[..], &[option, "10", "Kommunikation"]].concat();
        let outcome = write(&CliRunner::new(), dir.path(), &args);
        let text = format!("text 'Kommunikation' is longer than {option}: ");
        let limit = format!("), {option} 10.0 mm (71 px)");
        assert_eq!(outcome.code, 1, "{outcome:?}");
        assert!(outcome.stderr.starts_with(&text), "{outcome:?}");
        assert!(outcome.stderr.contains(&format!("{limit}\n")));
        let outcome = write(
            &CliRunner::new(),
            dir.path(),
            &[&["-f"], &args[..]].concat(),
        );
        assert_eq!(outcome.code, 0, "{outcome:?}");
        assert!(outcome.stdout.contains(&format!("warning: {text}")));
        assert!(outcome.stdout.contains(&format!("{limit}, clipped\n")));
        assert_eq!(read_label(dir.path()).width(), 71);
    }
}

#[test]
fn fr_lay_04_fixed_len_config_key() {
    // M11.8: the key applies before the first --fixed-length; V32 with max-length from the file
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");
    std::fs::write(&config, "fixed-length = 20\n").unwrap();
    let outcome = write(
        &CliRunner::new().config_path(&config),
        dir.path(),
        &["Rack"],
    );
    assert_eq!(outcome.code, 0, "{outcome:?}");
    // 20 mm at 180 dpi
    assert_eq!(read_label(dir.path()).width(), 142);
    let outcome = write(
        &CliRunner::new().config_path(&config),
        dir.path(),
        &["-f", "--fixed-length", "35px", "Rack 3 Port 12"],
    );
    assert!(
        outcome.stdout.contains(
            "warning: text 'Rack 3 Port 12' is longer than --fixed-length: 8.9 mm (63 px), \
             --fixed-length 4.9 mm (35 px), clipped\n"
        ),
        "{outcome:?}"
    );
    assert_eq!(read_label(dir.path()).width(), 35);
    std::fs::write(&config, "fixed-length = 20\nmax-length = \"30mm\"\n").unwrap();
    let outcome = write(&CliRunner::new().config_path(&config), dir.path(), &["x"]);
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (
            1,
            "pt-print: --fixed-length cannot be combined with --max-length: Invalid argument\n"
        )
    );
}

#[test]
fn fr_lay_03_config_keys() {
    // M11.7: max-length, max-font-size and min-font-size before the first option; "none"
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");
    std::fs::write(
        &config,
        "max-length = \"20mm\"\nmax-font-size = 7\nmin-font-size = 5\n",
    )
    .unwrap();
    let render = |runner: &CliRunner, args: &[&str]| {
        let outcome = write(runner, dir.path(), args);
        assert_eq!(outcome.code, 0, "{outcome:?}");
        read_label(dir.path())
    };
    let expected = render(
        &CliRunner::new(),
        &[
            "--max-length",
            "20",
            "--max-font-size",
            "7",
            "--min-font-size",
            "5",
            "Rack 3 Port 12",
        ],
    );
    assert_eq!(
        render(&CliRunner::new().config_path(&config), &["Rack 3 Port 12"]),
        expected
    );
    std::fs::write(&config, "max-length = \"none\"\nmax-font-size = \"none\"\n").unwrap();
    assert_eq!(
        render(&CliRunner::new().config_path(&config), &["Rack"]),
        render(&CliRunner::new(), &["Rack"])
    );
    std::fs::write(&config, "min-font-size = 10\nmax-font-size = 9\n").unwrap();
    let outcome = write(&CliRunner::new().config_path(&config), dir.path(), &["x"]);
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (
            1,
            "pt-print: --min-font-size 10 is larger than --max-font-size 9: Invalid argument\n"
        )
    );
    // only with a text block
    let outcome = write(&CliRunner::new().config_path(&config), dir.path(), &["-c"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
}

#[test]
fn fr_txt_07_tight_lines_config_key() {
    // M11.6: the key applies before the first --tight-lines/--no-tight-lines; V30 also with
    // --line-spacing from the configuration file
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");
    std::fs::write(&config, "tight-lines = true\n").unwrap();
    let render = |runner: &CliRunner, args: &[&str]| {
        let outcome = write(runner, dir.path(), args);
        assert_eq!(outcome.code, 0, "{outcome:?}");
        read_label(dir.path())
    };
    let lines = ["Hgj", "-n", "Agy"];
    let expected = render(
        &CliRunner::new().multi_label(),
        &[
            &["--tight-lines", "-t"][..],
            &lines,
            &["--no-tight-lines", "-t"],
            &lines,
        ]
        .concat(),
    );
    assert_ne!(
        expected,
        render(
            &CliRunner::new().multi_label(),
            &[&["-t"][..], &lines, &["-t"], &lines].concat()
        )
    );
    assert_eq!(
        render(
            &CliRunner::new().multi_label().config_path(&config),
            &[&["-t"][..], &lines, &["--no-tight-lines", "-t"], &lines].concat()
        ),
        expected
    );
    std::fs::write(&config, "tight-lines = true\nline-spacing = 1.2\n").unwrap();
    let outcome = write(
        &CliRunner::new().multi_label().config_path(&config),
        dir.path(),
        &["x"],
    );
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (
            1,
            "pt-print: --tight-lines cannot be combined with --line-spacing or --line-gap: \
             Invalid argument\n"
        )
    );
}

#[test]
fn q_141_measure_extra() {
    // global, the last one wins, also between a text block and its -n; the configuration key
    // applies without the option; an empty value turns it off
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");
    std::fs::write(&config, "measure-extra = \"ÄÖÜ\"\n").unwrap();
    let render = |runner: &CliRunner, args: &[&str]| {
        let outcome = write(runner, dir.path(), args);
        assert_eq!(outcome.code, 0, "{outcome:?}");
        read_label(dir.path())
    };
    let plain = render(&CliRunner::new(), &["--vbox", "measure", "Apfel"]);
    let extra = render(
        &CliRunner::new(),
        &["--vbox", "measure", "--measure-extra", "ÄÖÜ", "Apfel"],
    );
    assert_ne!(plain, extra);
    assert_eq!(
        render(
            &CliRunner::new(),
            &["--vbox", "measure", "-t", "Apfel", "--measure-extra", "ÄÖÜ"]
        ),
        extra
    );
    assert_eq!(
        render(
            &CliRunner::new().config_path(&config),
            &["--vbox", "measure", "Apfel"]
        ),
        extra
    );
    assert_eq!(
        render(
            &CliRunner::new().config_path(&config),
            &["--vbox", "measure", "--measure-extra", "", "Apfel"]
        ),
        plain
    );
    // no effect without --vbox measure
    assert_eq!(
        render(&CliRunner::new(), &["--measure-extra", "ÄÖÜ", "Apfel"]),
        render(&CliRunner::new(), &["Apfel"])
    );
}

#[test]
fn q_140_rule_overlaps_line() {
    // with --vbox cap the rule may not overlap a text line: an error with --font-size, a
    // smaller automatic size otherwise
    let dir = tempfile::tempdir().unwrap();
    let text = r"Hg\n---\nÄb";
    let outcome = write(
        &CliRunner::new(),
        dir.path(),
        &["--vbox", "cap", "-m", "--font-size", "16", text],
    );
    assert_eq!(outcome.code, 1);
    assert!(
        outcome
            .stderr
            .ends_with("horizontal rule overlaps line 1\ncould not render text\n"),
        "{outcome:?}"
    );
    let outcome = write(
        &CliRunner::new(),
        dir.path(),
        &["--vbox", "cap", "-m", text],
    );
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert!(
        outcome.stdout.contains("choosing font size=13.6"),
        "{outcome:?}"
    );
}

#[test]
fn fr_out_07_invert_order_and_configuration() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");
    std::fs::write(&config, "invert = true\n").unwrap();
    let image = |runner: &CliRunner, args: &[&str]| {
        let outcome = write(runner, dir.path(), args);
        assert_eq!(outcome.code, 0, "{}", outcome.stderr);
        read_label(dir.path())
    };
    let plain = CliRunner::new().multi_label();
    let configured = CliRunner::new().multi_label().config_path(&config);
    let inverted = image(&plain, &["--invert", "A", "--no-invert", "B"]);
    assert_eq!(image(&configured, &["A", "--no-invert", "B"]), inverted);
    assert_eq!(
        image(&configured, &["--no-invert", "A"]),
        image(&plain, &["A"])
    );
}

#[test]
fn fr_out_06_vmargin() {
    // M11.5: from its position on; the configuration key before the first one; px as given
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");
    std::fs::write(&config, "vmargin = [\"10px\", \"10px\"]\n").unwrap();
    let render = |runner: &CliRunner, args: &[&str]| {
        let outcome = write(runner, dir.path(), args);
        assert_eq!(outcome.code, 0, "{outcome:?}");
        read_label(dir.path())
    };
    let expected = render(
        &CliRunner::new().multi_label(),
        &["--vmargin", "10px", "HHH", "--vmargin", "0", "HHH"],
    );
    assert_eq!(
        render(
            &CliRunner::new().multi_label().config_path(&config),
            &["HHH", "--vmargin", "0", "HHH"]
        ),
        expected
    );
    assert_ne!(
        render(&CliRunner::new().multi_label(), &["HHH", "HHH"]),
        expected
    );
    let outcome = write(
        &CliRunner::new().multi_label(),
        dir.path(),
        &["--vmargin", "42px", "x"],
    );
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (
            1,
            "--vmargin of 42 px and 42 px leaves no dot on a tape of 84 px\n"
        )
    );
}

#[test]
fn v29_font_margin_config_key() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");
    std::fs::write(&config, "font-margin = 3\n").unwrap();
    let outcome = write(&CliRunner::new().config_path(&config), dir.path(), &["x"]);
    assert_eq!(outcome.code, 1, "{outcome:?}");
    assert!(
        outcome
            .stderr
            .contains("key 'font-margin' was removed, use 'vmargin'"),
        "{outcome:?}"
    );
}

#[test]
fn fr_txt_03_missing_characters() {
    // Q-210: an error, the first one; with -f one warning per character and font
    let dir = tempfile::tempdir().unwrap();
    let outcome = write(&CliRunner::new(), dir.path(), &["a字一", "-n", "字"]);
    assert_eq!(outcome.code, 1);
    assert_eq!(
        outcome.stderr,
        "no glyph for '字' (U+5B57) in font 'Roboto'\ncould not render text\n"
    );
    let args = ["-f", "-m", "a字一", "-n", "字 `字` a\u{fe0f}"];
    let outcome = write(&CliRunner::new(), dir.path(), &args);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    let warnings: Vec<&str> = outcome
        .stdout
        .lines()
        .filter(|line| line.starts_with("warning"))
        .collect();
    assert_eq!(
        warnings,
        [
            "warning: no glyph for '字' (U+5B57) in font 'Roboto'",
            "warning: no glyph for '一' (U+4E00) in font 'Roboto'",
            "warning: no glyph for '字' (U+5B57) in font 'Roboto Mono'",
        ]
    );
}

#[test]
fn fr_txt_03_symbol_fonts() {
    // Q-218
    let color = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/fonts/TestColor.ttf"
    );
    let dir = tempfile::tempdir().unwrap();
    let label = |args: &[&str]| {
        let outcome = write(&CliRunner::new(), dir.path(), args);
        assert_eq!(outcome.code, 0, "{args:?}: {outcome:?}");
        read_label(dir.path())
    };
    let symbols = |fonts: &str, text: &str| label(&["-s", "12", "--symbol-fonts", fonts, text]);
    let default = |text: &str| label(&["-s", "12", text]);
    let own_and_auto = format!("{color},auto");
    let auto_and_own = format!("auto, {color}");

    // `auto` is the default; the first font with a character supplies it, a glyph only in color
    // counts as missing
    assert_eq!(symbols("auto", "✓🔋"), default("✓🔋"));
    assert_eq!(symbols(&auto_and_own, "✓🔋"), default("✓🔋"));
    assert_eq!(symbols(&own_and_auto, "🔋"), default("🔋"));
    assert_ne!(symbols(&own_and_auto, "✓"), default("✓"));
    assert_eq!(symbols(&own_and_auto, "✓"), symbols(color, "✓"));
    // the font of the text comes first, and the styles of the given font count
    assert_eq!(symbols(color, "aµ"), default("aµ"));
    assert_ne!(symbols("Noto Emoji:bold", "🔋"), default("🔋"));
    // composed emoji, also with the skin tone left out
    let family = "👨\u{200d}👩\u{200d}👧";
    assert_eq!(symbols("Noto Emoji", family), default(family));
    assert_eq!(symbols("Noto Emoji", "👋🏽"), default("👋"));
    // in Markdown, also from a file (no V4), and in formulas
    let markdown = |fonts| label(&["-m", "-s", "12", "--symbol-fonts", fonts, "**✓**"]);
    assert_ne!(markdown(color), markdown("auto"));
    let formula = |fonts| {
        label(&[
            "--latex",
            "-s",
            "12",
            "--symbol-fonts",
            fonts,
            r"$\text{🔋}$",
        ])
    };
    assert_ne!(formula("Noto Emoji:bold"), formula("auto"));

    // only `auto` stands for an embedded font (E13); a style is named as given, also in bold code
    for (args, message) in [
        (
            &["--font", "auto code", "a"][..],
            "font 'auto code' not found\n",
        ),
        (
            &["--font", "auto code:bold", "a"],
            "font 'auto code' not found\n",
        ),
        (
            &["-m", "--code-font", "auto code", "`a`"],
            "font 'auto code' not found\n",
        ),
        (
            &["-m", "--code-font", "auto:fat", "**`a`**"],
            "unknown font style 'fat' in 'auto:fat'\n",
        ),
    ] {
        let outcome = write(&CliRunner::new(), dir.path(), args);
        assert_eq!(outcome.code, 1, "{outcome:?}");
        assert!(outcome.stderr.starts_with(message), "{outcome:?}");
    }

    // only the given fonts, so also no Roboto for Roboto Mono
    for (args, message) in [
        (
            ["--symbol-fonts", color, "🔋"],
            "no glyph for '🔋' (U+1F50B) in font 'Roboto'\ncould not render text\n",
        ),
        (
            ["--symbol-fonts", "Nope,auto", "a"],
            "font 'Nope' not found\n",
        ),
        (
            ["--symbol-fonts", "Roboto:fat", "a"],
            "unknown font style 'fat' in 'Roboto:fat'\n",
        ),
        (
            ["--symbol-fonts", "auto code", "a"],
            "font 'auto code' not found\n",
        ),
        (
            ["--symbol-fonts", "auto:bold", "a"],
            "pt-print: invalid value for --symbol-fonts: 'auto:bold'\n",
        ),
        (
            ["--symbol-fonts", "Roboto,", "a"],
            "pt-print: invalid value for --symbol-fonts: 'Roboto,'\n",
        ),
        (
            ["--symbol-fonts", "", "a"],
            "pt-print: invalid value for --symbol-fonts: ''\n",
        ),
    ] {
        let outcome = write(&CliRunner::new(), dir.path(), &args);
        assert_eq!(outcome.code, 1, "{outcome:?}");
        assert!(outcome.stderr.starts_with(message), "{outcome:?}");
    }
    let mono = ["--font", "Roboto Mono", "--symbol-fonts", "Noto Emoji", "₂"];
    assert_eq!(write(&CliRunner::new(), dir.path(), &mono).code, 1);
}

#[test]
fn fr_cfg_02_symbol_fonts_of_the_configuration() {
    // Q-218: until the first --symbol-fonts
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");
    std::fs::write(&config, "symbol-fonts = [\"Noto Emoji:bold\", \"auto\"]\n").unwrap();
    let label = |runner: CliRunner, args: &[&str]| {
        let outcome = write(&runner, dir.path(), args);
        assert_eq!(outcome.code, 0, "{outcome:?}");
        read_label(dir.path())
    };
    let configured = |args: &[&str]| label(CliRunner::new().config_path(&config), args);
    let plain = |args: &[&str]| label(CliRunner::new(), args);
    let bold = ["--symbol-fonts", "Noto Emoji:bold,auto", "🔋"];
    assert_eq!(configured(&["🔋"]), plain(&bold));
    assert_eq!(
        configured(&["--symbol-fonts", "auto", "🔋"]),
        plain(&["🔋"])
    );
}

#[test]
fn fr_cli_14_force_text() {
    // -f: the errors of text that does not fit become warnings on stdout, exit 0
    let dir = tempfile::tempdir().unwrap();
    for (args, warning) in [
        (
            vec!["--font-size", "30", r"Hg\nHg"],
            "warning: Font size 30 too large for 2 lines, clipped\n",
        ),
        (
            vec!["--line-spacing", "0.5", r"gjp\nÄÖÜ"],
            "warning: lines 1 and 2 overlap\n",
        ),
        (
            vec!["--vbox", "cap", "-m", "--font-size", "16", r"Hg\n---\nÄb"],
            "warning: horizontal rule overlaps line 1\n",
        ),
        // Q-210
        (
            vec!["Hi 字"],
            "warning: no glyph for '字' (U+5B57) in font 'Roboto'\n",
        ),
    ] {
        let outcome = write(&CliRunner::new(), dir.path(), &args);
        assert_eq!(outcome.code, 1, "{outcome:?}");
        let forced: Vec<&str> = ["-f"].into_iter().chain(args.iter().copied()).collect();
        let outcome = write(&CliRunner::new(), dir.path(), &forced);
        assert_eq!(outcome.code, 0, "{outcome:?}");
        assert!(outcome.stdout.contains(warning), "{outcome:?}");
        // -q suppresses the warning
        let quiet: Vec<&str> = ["-q"].into_iter().chain(forced.iter().copied()).collect();
        let outcome = write(&CliRunner::new(), dir.path(), &quiet);
        assert_eq!(outcome.code, 0, "{outcome:?}");
        assert!(!outcome.stdout.contains("warning"), "{outcome:?}");
    }
}

#[test]
fn fr_cli_14_force_image_and_abbreviation() {
    // FR-IMG-01: an image higher than the tape is an error with -w as well; --force is -f,
    // --force-tape-width needs at least --force-
    let dir = tempfile::tempdir().unwrap();
    let image = dir.path().join("tall.png");
    let mut tall = Bitmap::new(4, 100);
    tall.set(1, 50, true);
    std::fs::write(&image, tall.to_png().unwrap()).unwrap();
    let image = image.to_str().unwrap();
    let outcome = write(&CliRunner::new(), dir.path(), &["-i", image]);
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (
            1,
            format!("image '{image}' is higher than the tape: 100 px, tape 76 px\n").as_str()
        )
    );
    let out = dir.path().join("out.png");
    let out = out.to_str().unwrap();
    let outcome = CliRunner::new().invoke(["--force-", "76", "-w", out, "--force", "-i", image]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert_eq!(read_label(dir.path()).height(), 76);
    // `--force 76` is the switch and the text 76, so the tape width is missing
    let outcome = CliRunner::new().invoke(["--force", "76", "-w", out]);
    assert_ne!(outcome.code, 0, "{outcome:?}");
}

#[test]
fn q_138_ignored_distribution_warning() {
    let dir = tempfile::tempdir().unwrap();
    let args = [
        "--valign",
        "top",
        "--line-distribution",
        "evenly",
        r"Hxg\nAbc",
    ];
    let outcome = write(&CliRunner::new(), dir.path(), &args);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert!(
        outcome
            .stdout
            .starts_with("warning: --line-distribution evenly ignored, --valign top applies\n"),
        "{outcome:?}"
    );
    let evenly = read_label(dir.path());
    // the same compact block as around
    let outcome = write(
        &CliRunner::new(),
        dir.path(),
        &["--valign", "top", r"Hxg\nAbc"],
    );
    assert!(!outcome.stdout.contains("warning"), "{outcome:?}");
    assert_eq!(read_label(dir.path()), evenly);
    // quiet suppresses the warning
    let mut quiet = vec!["-q"];
    quiet.extend_from_slice(&args);
    let outcome = write(&CliRunner::new(), dir.path(), &quiet);
    assert_eq!((outcome.stdout.as_str(), outcome.stderr.as_str()), ("", ""));
}

#[test]
fn q_138_config_auto_and_valign_priority() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");
    std::fs::write(
        &config,
        "valign = \"bottom\"\nline-distribution = \"between\"\nline-spacing = \"auto\"\n",
    )
    .unwrap();
    let outcome = write(
        &CliRunner::new().config_path(&config),
        dir.path(),
        &[r"Hxg\nAbc"],
    );
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert!(
        outcome
            .stdout
            .contains("warning: --line-distribution between ignored, --valign bottom applies"),
        "{outcome:?}"
    );
    // --valign center resets the priority
    let outcome = write(
        &CliRunner::new().config_path(&config),
        dir.path(),
        &["--valign", "center", r"Hxg\nAbc"],
    );
    assert!(!outcome.stdout.contains("warning"), "{outcome:?}");
}

#[test]
fn fr_txt_07_lines_overlap() {
    let dir = tempfile::tempdir().unwrap();
    for markdown in [false, true] {
        let mut args = vec!["--line-spacing", "0.5", r"gjp\nÄÖÜ"];
        if markdown {
            args.push("-m");
        }
        let outcome = write(&CliRunner::new(), dir.path(), &args);
        assert_eq!(outcome.code, 1);
        assert!(
            outcome
                .stderr
                .ends_with("lines 1 and 2 overlap\ncould not render text\n"),
            "{outcome:?}"
        );
    }
    // a larger factor keeps them apart
    let outcome = write(
        &CliRunner::new(),
        dir.path(),
        &["--line-spacing", "1", r"gjp\nÄÖÜ"],
    );
    assert_eq!(outcome.code, 0, "{outcome:?}");
}

#[test]
fn fr_txt_07_fixed_size_too_large() {
    let dir = tempfile::tempdir().unwrap();
    let outcome = write(
        &CliRunner::new(),
        dir.path(),
        &["--font-size", "10", "--line-gap", "15mm", r"a\nb"],
    );
    assert_eq!(outcome.code, 1);
    assert_eq!(
        outcome.stderr,
        "Font size 10 too large for 2 lines\ncould not render text\n"
    );
}

#[test]
fn q_52_write_error_exits_1() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("missing/out.png");
    let outcome = CliRunner::new().invoke([
        "--force-tape-width",
        "76",
        "-w",
        out.to_str().unwrap(),
        "-t",
        "x",
    ]);
    assert_eq!(outcome.code, 1);
    assert_eq!(
        outcome.stderr,
        format!("writing image '{}' failed\n", out.display())
    );
}

#[test]
fn q_53_non_positive_force_tape_width() {
    let outcome = CliRunner::new().invoke(["--force-tape-width", "-3", "-w", "x.png", "-t", "x"]);
    assert_eq!(outcome.code, 1);
    assert_eq!(
        outcome.stderr,
        "pt-print: invalid value for --force-tape-width: '-3'\n"
    );
}

#[test]
fn fr_out_02_nothing_to_render_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let outcome = write(&CliRunner::new(), dir.path(), &[]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert!(!dir.path().join("out.png").exists());
}

#[test]
fn fr_md_06_markdown_label() {
    let dir = tempfile::tempdir().unwrap();
    let outcome = write(
        &CliRunner::new(),
        dir.path(),
        &[
            "-m",
            "-t",
            "**fett** `code`",
            "-n",
            "---",
            "-n",
            "++unter++ ~~durch~~",
        ],
    );
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (0, ""),
        "{outcome:?}"
    );
    assert!(
        outcome.stdout.starts_with("choosing font size="),
        "{outcome:?}"
    );
    assert_golden("fr-md-06-cli", &read_label(dir.path()));
}

#[test]
fn fr_md_04_rule_not_between_lines() {
    let dir = tempfile::tempdir().unwrap();
    for args in [
        &["-m", "-t", "---", "-n", "x"][..],
        &["-m", "-t", "x", "-n", "---"],
        &["-m", "-t", "x", "-n", "---", "-n", "***", "-n", "y"],
    ] {
        let outcome = write(&CliRunner::new(), dir.path(), args);
        assert_eq!(
            (outcome.code, outcome.stderr.as_str()),
            (
                1,
                "a horizontal rule must be placed between two lines of text\n"
            ),
            "{args:?}"
        );
        assert!(!dir.path().join("out.png").exists());
    }
}

/// The label of `args`, which must succeed.
fn label_of(runner: &CliRunner, dir: &Path, args: &[&str]) -> Bitmap {
    let outcome = write(runner, dir, args);
    assert_eq!(outcome.code, 0, "{args:?}: {outcome:?}");
    read_label(dir)
}

#[test]
fn fr_txt_08_text_file_like_text() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let file = dir.join("text.txt");
    std::fs::write(&file, "foo\r\nbar\r\n").unwrap();
    let file = file.to_str().unwrap();
    let none = CliRunner::new();
    let stdin = CliRunner::new().stdin("foo\nbar\n");
    let expected = label_of(&none, dir, &["-t", "foo\nbar"]);
    assert_eq!(label_of(&none, dir, &["--text-file", file]), expected);
    assert_eq!(label_of(&stdin, dir, &["--text-file", "-"]), expected);
    // position, settings, sections and `-n`, which still splits at `\n`
    assert_eq!(
        label_of(
            &stdin,
            dir,
            &["-a", "r", "A", "--text-file", "-", "-n", r"x\ny", "B"]
        ),
        label_of(&none, dir, &["-a", "r", "A", "foo\nbar\nx\ny", "B"])
    );
}

/// `\n` in a file stays text; Markdown applies.
#[test]
fn fr_txt_08_escapes_and_markdown() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let none = CliRunner::new();
    let escaped = CliRunner::new().stdin(r"C:\new");
    let label = label_of(&escaped, dir, &["--text-file", "-"]);
    assert_ne!(label, label_of(&none, dir, &["-t", r"C:\new"]));
    let bold = CliRunner::new().stdin("**x**\n");
    assert_eq!(
        label_of(&bold, dir, &["-m", "--text-file", "-"]),
        label_of(&none, dir, &["-m", "-t", "**x**"])
    );
    // `-t -` stays a dash
    let dash = label_of(&bold, dir, &["-t", "-"]);
    assert_eq!(dash, label_of(&none, dir, &["-t", "-"]));
}

#[test]
fn fr_txt_08_errors() {
    let dir = tempfile::tempdir().unwrap();
    for (stdin, file, message) in [
        (
            &b"x"[..],
            "/no/such.txt",
            "could not read text file '/no/such.txt'\n",
        ),
        (b"\xff", "-", "text file '-' is not valid UTF-8\n"),
        (b"\n", "-", "text file '-' is empty\n"),
    ] {
        let outcome = write(
            &CliRunner::new().stdin(stdin),
            dir.path(),
            &["--text-file", file],
        );
        assert_eq!((outcome.code, outcome.stderr.as_str()), (1, message));
        assert!(!dir.path().join("out.png").exists());
    }
}

/// Positional text files; a Markdown file switches on `-m` for all texts (Q-178).
#[test]
fn fr_cli_01_positional_text_files() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let path = |name: &str| dir.join(name).to_str().unwrap().to_owned();
    let (txt, md) = (path("a.txt"), path("a.md"));
    for file in [&txt, &md] {
        std::fs::write(file, "**x**\ny\n").unwrap();
    }
    let none = CliRunner::new();
    let plain = label_of(&none, dir, &["-t", "**x**\ny", "*z*"]);
    let markdown = label_of(&none, dir, &["-m", "-t", "**x**\ny", "*z*"]);
    assert_ne!(plain, markdown);
    assert_eq!(label_of(&none, dir, &[&txt, "*z*"]), plain);
    assert_eq!(label_of(&none, dir, &[&md, "*z*"]), markdown);
    assert_eq!(label_of(&none, dir, &["--no-markdown", &md, "*z*"]), plain);
    assert_eq!(label_of(&none, dir, &["--text-file", &md, "*z*"]), plain);
    // the file wins over the configuration
    let config = dir.join("config.toml");
    std::fs::write(&config, "markdown = false\n").unwrap();
    let configured = CliRunner::new().config_path(config);
    assert_eq!(label_of(&configured, dir, &[&md, "*z*"]), markdown);
    // no silent fallback to text
    let missing = write(&none, dir, &["/no/such.md"]);
    assert_eq!(missing.code, 1);
    assert_eq!(missing.stderr, "could not read text file '/no/such.md'\n");
}

/// The positional `-` is text or a PNG image by its content (Q-178).
#[test]
fn fr_cli_01_positional_stdin() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let none = CliRunner::new().multi_label();
    let text = CliRunner::new().multi_label().stdin("foo\nbar\n");
    assert_eq!(
        label_of(&text, dir, &["A", "-", "-n", "x"]),
        label_of(&none, dir, &["A", "foo\nbar\nx"])
    );

    // higher than the tape: scaled down like -I
    let mut image = Bitmap::new(100, 100);
    for i in 0..100 {
        image.set(i, i, true);
        image.set(i, 0, true);
    }
    let bytes = image.to_png().unwrap();
    let file = dir.join("logo.png");
    std::fs::write(&file, &bytes).unwrap();
    let file = file.to_str().unwrap();
    let other = dir.join("a.txt");
    std::fs::write(&other, "foo").unwrap();
    let other = other.to_str().unwrap();
    let png = CliRunner::new().multi_label().stdin(bytes);
    for rest in [
        &[][..],
        &["B"],
        &["-n", "x", "-n", "y", other],
        &["-c", "-n", "x"],
    ] {
        let args = |first| [&["A", first][..], rest].concat();
        assert_eq!(
            label_of(&png, dir, &args("-")),
            label_of(&none, dir, &args(file)),
            "{rest:?}"
        );
    }
    // cuts after the image keep their place
    let sections = |runner: &CliRunner, first: &str| {
        let outcome = write(runner, dir, &[first, "-n", "x", "-C", "B"]);
        assert_eq!(outcome.code, 0, "{outcome:?}");
        ["out-1.png", "out-2.png"].map(|name| std::fs::read(dir.join(name)).unwrap())
    };
    assert_eq!(sections(&png, "-"), sections(&none, file));

    for (stdin, message) in [
        (
            &b"\xff\xd8\xff"[..],
            "standard input is neither UTF-8 text nor a PNG image\n",
        ),
        (b"", "text file '-' is empty\n"),
        (b"\x89PNG\r\n\x1a\nbroken", "failed to load image file\n"),
    ] {
        let outcome = write(&CliRunner::new().multi_label().stdin(stdin), dir, &["-"]);
        assert_eq!(outcome.code, 1, "{outcome:?}");
        assert!(outcome.stderr.ends_with(message), "{outcome:?}");
    }
}

/// `![](-)` reads the image from stdin and gives the same label as the file.
#[test]
fn fr_md_05_image_from_stdin() {
    let dir = tempfile::tempdir().unwrap();
    let mut image = Bitmap::new(20, 20);
    for i in 0..20 {
        image.set(i, i, true);
    }
    let bytes = image.to_png().unwrap();
    std::fs::write(dir.path().join("logo.png"), &bytes).unwrap();
    let label = |runner: CliRunner, text: &str| {
        let outcome = write(&runner, dir.path(), &["-m", "-t", text]);
        assert_eq!(outcome.code, 0, "{outcome:?}");
        read_label(dir.path())
    };
    // forward slashes: backslashes are escapes in Markdown
    let path = dir.path().join("logo.png");
    let path = path.to_str().unwrap().replace('\\', "/");
    let from_file = label(CliRunner::new(), &format!("![](<{path}>) A"));
    let from_stdin = label(CliRunner::new().stdin(bytes), "![](-) A");
    assert_eq!(from_stdin, from_file);
}

#[test]
fn fr_md_05_image_errors() {
    let dir = tempfile::tempdir().unwrap();
    let outcome = write(
        &CliRunner::new(),
        dir.path(),
        &["-m", "-t", "![logo](https://example.com/logo.png)"],
    );
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (
            1,
            "only local image paths are supported: https://example.com/logo.png\n"
        )
    );
    let outcome = write(
        &CliRunner::new(),
        dir.path(),
        &["-m", "-t", "![logo](file:///no/such.png)"],
    );
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (1, "could not load image '/no/such.png'\n")
    );
}

/// FR-MD-05, Q-261: `%XX` is decoded in a file URL, not in a path.
#[test]
fn fr_md_05_encoded_file_url() {
    let dir = tempfile::tempdir().unwrap();
    let image = |url: &str| {
        let text = format!("![]({url})");
        write(&CliRunner::new(), dir.path(), &["-m", "-t", &text])
    };
    let path = dir.path().join("my lögo.png");
    let mut dot = Bitmap::new(20, 20);
    dot.set(3, 3, true);
    std::fs::write(&path, dot.to_png().unwrap()).unwrap();
    let folder = dir.path().to_str().unwrap().replace('\\', "/");
    let folder = folder.trim_start_matches('/');
    let outcome = image(&format!("file:///{folder}/my%20l%C3%B6go.png"));
    assert_eq!(outcome.code, 0, "{outcome:?}");
    for (url, shown) in [
        ("file:///no/my%20logo.png", "/no/my logo.png"),
        ("/no/my%20logo.png", "/no/my%20logo.png"),
    ] {
        let outcome = image(url);
        assert_eq!(outcome.code, 1, "{outcome:?}");
        assert_eq!(outcome.stderr, format!("could not load image '{shown}'\n"));
    }
    // also in a value of a table (FR-EXT-09)
    let text = format!("![](file:///{folder}/{{name}}.png)");
    let table = b"name\nmy%20l%C3%B6go\n".to_vec();
    let outcome = write(
        &CliRunner::new().stdin(table),
        dir.path(),
        &["--data", "-", "-m", "-t", &text],
    );
    assert_eq!(outcome.code, 0, "{outcome:?}");
}

#[test]
fn fr_md_01_without_markdown_markers_are_text() {
    let dir = tempfile::tempdir().unwrap();
    let plain = write(&CliRunner::new(), dir.path(), &["-t", "**x**"]);
    assert_eq!(plain.code, 0, "{plain:?}");
    let plain_label = read_label(dir.path());
    let markdown = write(&CliRunner::new(), dir.path(), &["-m", "-t", "**x**"]);
    assert_eq!(markdown.code, 0, "{markdown:?}");
    assert!(read_label(dir.path()).width() < plain_label.width());
}

#[test]
fn fr_mrk_02_pad_in_mm_and_px() {
    // 12 mm tape at 180 dpi: 2.5 mm = 17.7 → 18 px, 10 mm = 70.9 → 71 px.
    for (pad, width) in [
        ("2,5", 18),
        ("2.5mm", 18),
        ("10", 71),
        ("30px", 30),
        ("0.1", 1),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let outcome = write(&CliRunner::new(), dir.path(), &["-p", pad]);
        assert_eq!(outcome.code, 0, "{outcome:?}");
        assert_eq!(read_label(dir.path()).width(), width, "{pad}");
    }
}

/// The files written before an error are named.
#[test]
fn fr_out_02_files_before_an_error_are_shown() {
    let dir = tempfile::tempdir().unwrap();
    // the third file cannot be written
    std::fs::create_dir(dir.path().join("w-3.png")).unwrap();
    let file = dir.path().join("w.png");
    let file = file.to_str().unwrap();
    let args = [
        "--force-tape-width",
        "76",
        "-w",
        file,
        "--sequence",
        "1:4",
        "P{n}",
    ];
    let outcome = CliRunner::new().invoke(args);
    assert_eq!(outcome.code, 1, "{outcome:?}");
    let named = |number: u32| {
        outcome
            .stdout
            .contains(&format!("w-{number}.png' requires "))
    };
    assert_eq!(
        [1, 2, 3, 4].map(named),
        [true, true, false, false],
        "{outcome:?}"
    );
    assert!(outcome.stderr.contains("w-3.png' failed"), "{outcome:?}");
}
