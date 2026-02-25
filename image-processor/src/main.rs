use std::{
    ffi::{CString, c_char},
    fs::{self, File},
    io::BufWriter,
    path::{Path, PathBuf},
};

use anyhow::{Context, anyhow};
use clap::Parser;
use image::{ImageReader, RgbaImage};
use libloading::Library;

#[derive(Debug, clap::Parser)]
struct Cli {
    /// Input image file
    #[arg(short = 'i', long, value_name = "FILE")]
    input: PathBuf,

    /// Output image file
    #[arg(short = 'o', long, value_name = "FILE")]
    output: Option<PathBuf>,

    /// Overwrite output file if it exists
    #[arg(long)]
    overwrite: bool,

    /// Name of the plugin used
    #[arg(short = 'p', long, required = true, value_name = "NAME")]
    plugin: String,

    /// Plugin parameters as a string
    #[arg(long = "plugin-params", value_name = "STRING")]
    #[arg(conflicts_with_all = ["plugin_params_file", "plugin_params"])]
    plugin_params_str: Option<String>,

    /// File with plugin parameters
    #[arg(long, value_name = "FILE")]
    #[arg(conflicts_with_all = ["plugin_params_str", "plugin_params"])]
    plugin_params_file: Option<PathBuf>,

    /// Plugin search path
    #[arg(long, value_name = "PATH")]
    plugin_search_path: Option<PathBuf>,

    /// Plugins parameters as command line arguments
    #[arg(last = true, allow_hyphen_values = true, value_name = "PLUGIN PARAMS")]
    plugin_params: Vec<String>,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    let input = ImageReader::open(&cli.input).context("Failed to open input image file")?;
    let input_format = input
        .format()
        .ok_or(anyhow!("Failed to determine input image file format"))?;

    let output = match cli.output {
        Some(output) => output,
        None => get_output_from_input(&cli.input).context("Failed to get output file name")?,
    };
    let mut output = BufWriter::new(
        match cli.overwrite {
            true => File::create(output),
            false => File::create_new(output),
        }
        .context("Failed to create output image file")?,
    );

    let plugin = Plugin::load(
        &get_plugin(&cli.plugin, cli.plugin_search_path.as_ref())
            .context("Failed to get plugin file name")?,
    )
    .context("Failed to load plugin")?;

    let image = input
        .decode()
        .context("Failed to read input image file")?
        .into_rgba8();

    let params = if let Some(params) = cli.plugin_params_str {
        params
    } else if let Some(params_file) = cli.plugin_params_file {
        fs::read_to_string(params_file).context("Failed to read file with plugin parameters")?
    } else {
        cli.plugin_params.join(" ")
    };

    let image = plugin
        .process_image(image, &params)
        .context("Failed to process image")?;

    image
        .write_to(&mut output, input_format)
        .context("Failed to write image to output file")
}

fn get_output_from_input(input: &Path) -> anyhow::Result<PathBuf> {
    let mut filename = input
        .file_stem()
        .ok_or(anyhow!("input file name cannot be determined"))?
        .to_os_string();

    filename.push(".processed");

    if let Some(extension) = input.extension() {
        filename.push(".");
        filename.push(extension);
    }

    Ok(input.with_file_name(filename))
}

fn get_plugin(plugin_name: &str, plugin_search_path: Option<&PathBuf>) -> anyhow::Result<PathBuf> {
    let plugin_lib_name = get_plugin_lib_name(plugin_name);
    match plugin_search_path {
        Some(path) => Ok(path.with_file_name(plugin_lib_name)),
        None => Ok(std::env::current_exe()?.with_file_name(plugin_lib_name)),
    }
}

#[cfg(target_os = "linux")]
fn get_plugin_lib_name(plugin_name: &str) -> String {
    format!("lib{plugin_name}.so")
}

#[cfg(target_os = "windows")]
fn get_plugin_lib_name(plugin_name: &str) -> String {
    format!("{plugin_name}.dll")
}

type ProcessImageFn =
    unsafe extern "C" fn(width: u32, height: u32, rgba_data: *mut u8, params: *const c_char);

struct Plugin {
    library: Library,
}

impl Plugin {
    fn load(filename: &PathBuf) -> anyhow::Result<Self> {
        // SAFETY: Loading a third-party library (plugin) is a potentially dangerous
        // operation due to the possibility of code execution during loading and
        // unloading (see the libloading crate documentation for details).
        // In this case, we need to wrap the call in an unsafe block somewhere and
        // shift the responsibility for choosing a correctly written plugin to the
        // end user of the program. We can't do more than that.
        let library = unsafe { Library::new(filename) }?;

        Ok(Self { library })
    }

    fn process_image(&self, image: RgbaImage, params: &str) -> anyhow::Result<RgbaImage> {
        // SAFETY: A correctly written plugin should export the process_image function
        // with the specified signature.
        let process_image_fn = unsafe { self.library.get::<ProcessImageFn>("process_image") }?;

        let width = image.width();
        let height = image.height();
        let mut rgba_data = image.into_raw();
        let params = CString::new(params)?;

        // SAFETY: A correctly written plugin should ensure that the function executes
        // without undefined behavior, and the processing result will be stored in the
        // same buffer. We guarantee that all arguments to the plugin's called function
        // are correct.
        unsafe { process_image_fn(width, height, rgba_data.as_mut_ptr(), params.as_ptr()) };

        RgbaImage::from_raw(width, height, rgba_data).ok_or(anyhow!("Unexpected error"))
    }
}
