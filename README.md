### Module 4 Project
### Image processor with plugins

#### image-processor

A command-line application for image processing. It loads an image from an input file,
passes it to the selected plugin, and saves the processed image to an output file.

A compatible plugin must provide the following function:
```C
extern "C" void process_image(
    uint32_t width,     /* Image width */
    uint32_t height,    /* Image height */
    uint8_t *rgba_data, /* Image data in RGBA8 format with a total size of (4 * width * height) bytes */
    const char *params  /* UTF-8 string with plugin parameters */
);
```
The application ensures that valid parameters are passed when calling the plugin function.
The plugin must guarantee correct operation with the buffer and return the result of image processing
in the same buffer.

Using the application:
```
Usage: image-processor [OPTIONS] --input <FILE> --plugin <NAME> [-- <PLUGIN PARAMS>...]

Arguments:
  [PLUGIN PARAMS]...  Plugins parameters as command line arguments

Options:
  -i, --input <FILE>               Input image file
  -o, --output <FILE>              Output image file
      --overwrite                  Overwrite output file if it exists
  -p, --plugin <NAME>              Name of the plugin used
      --plugin-params <STRING>     Plugin parameters as a string
      --plugin-params-file <FILE>  File with plugin parameters
      --plugin-search-path <PATH>  Plugin search path
  -h, --help                       Print help
```
Parameters can be passed to the plugin in three ways:
1. Via the `--plugin-params` parameter.  
   Example: `--plugin-params="<plugin parameters...>"`
2. Via a file and the `--plugin-params-file` parameter:  
   Example: `--plugin-params-file=/path/to/file/with/parameters`.  
   In this case, the file is read as a string, and this string is passed to the plugin.
3. Via command line arguments after `--`.  
   Example: `image-processor <application parameters> -- <plugin parameters...>`.  
   In this case, all parameters after `--` are combined into a single string and passed to the plugin.

The default path for searching plugins is the directory where the application executable file is located.

The name of the library containing the plugin is formed from the specified plugin name
(the `--plugin` option) as follows:
- Linux: `lib<NAME>.so`
- Windows: `<NAME>.dll`

If the output file name is not specified, it will be generated automatically from the input file name by
adding the string `.processed.png` to the input file name.

Examples:
- `image.png` => `image.processed.png`
- `/home/user/Pictures/Photo.png` => `/home/user/Pictures/Phone.processed.png`

The program's output is saved in PNG format.

#### blur-plugin

A plugin that implements Gaussian blurring of images.

https://en.wikipedia.org/wiki/Gaussian_blur

Plugin parameters:
```
--radius=<VALUE>      blur radius in pixels (default is 3)
--sigma=<VALUE>       standard deviation (default value depends on the radius)
--iterations=<VALUE>  number of iterations (default is 1)
```

Examples of use:

`image-processor -i image.png -p blur -- --radius=10`

`image-processor -i image.png -p blur --plugin-params="--radius=5 --iterations=5"`

The `clap` crate is used to parse parameters from a string.

#### mirror-plugin

A plugin that flips images horizontally, vertically, or both.

Plugin parameters:
```
--horizontal  flip horizontally
--vertical    flip vertically
```

Examples of use:

`image-processor -i image.png -p mirror -- --horizontal`

`image-processor -i image.png -p mirror -- --horizontal --vertical`

`image-processor -i image.png -p mirror --plugin-params="--vertical"`

The `clap` crate is used to parse parameters from a string.
