use gtk4::prelude::*;
use gtk4::{Application, Switch, ApplicationWindow, Button, Entry, Orientation, Label, FileDialog};
use yt_dlp::Youtube;
use std::path::{PathBuf, Path};
use glib::clone;
use dirs_next::home_dir;
use gtk4::gio;



struct DownloaderOpts {
    audio_only: bool,
    embed_metadata: bool,
    no_playlist: bool,
    output_dir: PathBuf,
}

fn make_option(label_given: &str) -> (gtk4::Box, gtk4::Switch) {
    let label = Label::builder()
        .label(format!("    {}", label_given))
        .wrap(false)
        .build();
    let button = Switch::builder()
        .build();

    let container = gtk4::Box::builder().orientation(Orientation::Horizontal).spacing(10).build();
    container.append(&label);
    container.append(&button.clone());
    return (container, button)
}

async fn ensure_binaries(opts: &DownloaderOpts) -> Result<(PathBuf, PathBuf), Box<dyn std::error::Error>> {
    let binary_dir = PathBuf::from(Path::join(&home_dir().unwrap(), ".local/share/Youcleus"));
    std::fs::create_dir_all(&binary_dir)?;
    let download_dir = &opts.output_dir.to_path_buf();
    println!("Binary_DIR: {:?}", &binary_dir);
    let yt = binary_dir.join("yt-dlp");
    let ff = binary_dir.join("ffmpeg");

    if yt.exists() && ff.exists() {
        return Ok((binary_dir, download_dir.to_path_buf()));
    }

    // Auto-install
    let _ = Youtube::with_new_binaries(&binary_dir, &download_dir).await?;

    Ok((binary_dir, download_dir.to_path_buf()))
}

async fn download_video(url: &str, opts: DownloaderOpts) -> Result<(), Box<dyn std::error::Error>> {
    if url.is_empty() {
        return Ok(())
    }
    let (bin, out) = ensure_binaries(&opts).await?;

    let yt = bin.join("yt-dlp");

    let mut fetcher = tokio::process::Command::new(yt);

    fetcher.arg(url)
        .arg("-P")
        .arg(out.display().to_string())
        .arg("-o")
        .arg("%(title)s.%(ext)s");

    if opts.audio_only {
        fetcher.arg("-x");
        fetcher.arg("--audio-format=mp3");
        println!("Got Option: Audio_Only");
    }

    if opts.embed_metadata {
        fetcher.arg("--add-metadata");
        fetcher.arg("--embed-thumbnail");
        println!("Got Option: Embed Metadata");
    }

    if ! opts.no_playlist {
        fetcher.arg("--no-playlist");
        println!("Got Option: No Download Playlist");
    }

    let status = fetcher.status().await?;
    
    if !status.success() {
        return Err("yt-dlp Failed".into())
    }
    
    println!("Video Downloaded at: {:?}", out.as_os_str());

    Ok(())
}

fn build_ui(app: &Application) {
    let entry = Entry::builder()
        .placeholder_text("Enter the url here")
        .margin_top(20)
        .margin_bottom(20)
        .margin_start(20)
        .margin_end(20)
        .build();

    let button = Button::builder()
        .label("Download")
        .margin_top(20)
        .margin_bottom(20)
        .margin_start(20)
        .margin_end(20)
        .build();
    //Adding a toggle for audios
    let (container_for_audio, switch_audio) = make_option("Audio Only");
    let (container_for_metadata, switch_metadata) = make_option("Embed Metadata");
    let (container_for_playlist, switch_playlist) = make_option("Download Playlist");
    let button_outdir = Button::builder().label("Select An Output Directory")
        .margin_start(20)
        .margin_end(20)
        .build(); 
    let selected_outdir = std::rc::Rc::new(std::cell::RefCell::new(None::<PathBuf>));
   
    
    let window = ApplicationWindow::builder()
        .application(app)
        .title("yt-dlp GTK Downloader")
        .default_width(500)
        .default_height(200)
        .build();

    let window_clone = window.clone();
    let outdir_clone = selected_outdir.clone();

    //File Dialog
    button_outdir.connect_clicked(
        move |_| {
            let dialog = FileDialog::builder()
                .title("Select A Directory")
               .build();
            let value = outdir_clone.clone();
            dialog.select_folder(
                Some(&window_clone),
                gio::Cancellable::NONE,
                move |result| {
                    match result {
                        Ok(file) => {
                            if let Some(path) = file.path() {
                                *value.borrow_mut() = Some(path.clone());
                            }
                        },
                        Err(e) => {
                            eprintln!("Error: {:?}", e)
                        }
                    }
                }
            );

        }
    );

    let container_options = gtk4::Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(10)
        .build();
    container_options.append(&container_for_audio);
    container_options.append(&container_for_metadata);
    container_options.append(&container_for_playlist);
    container_options.append(&button_outdir);

    let container = gtk4::Box::builder()
        .orientation(Orientation::Vertical)
        .build();

    container.append(&entry);
    container.append(&container_options);
    container.append(&button);
    button.connect_clicked(clone!(
    #[strong] entry,
    #[strong] switch_audio,
    #[strong] switch_metadata,
    #[strong] switch_playlist,
    #[strong] selected_outdir,
    move |_| {
        let url = entry.text().to_string();
        let audio = switch_audio.is_active();
        let metadata = switch_metadata.is_active();
        let playlist = switch_playlist.is_active();
        let outdir = selected_outdir.borrow().clone();
        let fallback_dir = home_dir().expect("Every Linux System has a home directory please do not kid.");
        let opts = DownloaderOpts {
                audio_only: audio,
                embed_metadata: metadata,
                no_playlist: playlist,
                output_dir: outdir.unwrap_or(fallback_dir),
        };
        // Spawn the async download inside Tokio
        tokio::spawn(async move {
            if let Err(err) = download_video(&url, opts).await {
                eprintln!("Download failed: {}", err);
            }
        });
    }));


    window.set_child(Some(&container));
    window.present();
}

#[tokio::main]
async fn main() {
    let app = Application::builder()
        .application_id("org.yash.ytdlp")
        .build();

    app.connect_activate(build_ui);
    app.run();
}

