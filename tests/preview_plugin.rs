use laravel::http::client;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_plugin_can_be_tried_from_its_file(app: Application) {
    let _http = client::fake().with("example.com/*", json!({ "trains": 3 }));
    let folder = std::env::temp_dir().join(format!("ferropaper-preview-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("trains.tsx");
    std::fs::write(
        &file,
        "export default definePlugin({
            permissions: { hosts: ['example.com'] },
            settings: { limit: { label: 'Limit', default: 1, max: 5 } },
            data: async () => (await fetch('https://example.com/trains')).json(),
            render({ trains }, { width, settings: { limit } }) {
                console.log(`${trains} trains, ${limit} at most`);
                if (limit === 5) skip('Too many');
                if (width === 400) throw new Error('No room');
                return <Text>{trains}</Text>;
            },
        });",
    )
    .unwrap();
    let (file, output) = (file.to_str().unwrap(), folder.to_str().unwrap());
    let preview = |options: &[&str]| {
        let arguments = [&["plugin:preview", file, "--output", output], options].concat();

        app.command_args(arguments)
    };

    // It runs without anyone allowing its permissions, and one size can fail while the others draw...
    preview(&["--set", "limit=2"])
        .await
        .assert_exit_code(1)
        .assert_output_contains("trains-800x240.png")
        .assert_output_contains("3 trains, 2 at most")
        .assert_error_output_contains("400x240: trains.tsx:8:");
    let image = std::fs::read(folder.join("trains-800x240.png")).unwrap();
    let info = png::Decoder::new(std::io::Cursor::new(image)).read_info().unwrap();
    assert_eq!(info.info().size(), (800, 240));
    assert!(!folder.join("trains-400x240.png").exists());

    preview(&["--set", "limit=5", "--size", "800x480"])
        .await
        .assert_successful()
        .assert_output_contains("800x480: skipped: Too many");
    preview(&["--set", "limit=6", "--size", "800x480"])
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("limit: Enter 5 or less.");

    std::fs::remove_dir_all(&folder).unwrap();
}
