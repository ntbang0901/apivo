use rquickjs::{Ctx, Exception, Function, Object, Result, function::MutFn};

use super::{Bytes, read, write};
use deflater::Deflater;
use inflater::Inflater;

mod deflater;
mod inflater;

/// Size of each chunk returned to JavaScript.
const CHUNK: usize = 64 * 1024;

pub fn functions<'js>(ctx: &Ctx<'js>) -> Result<Object<'js>> {
    let object = Object::new(ctx.clone())?;
    object.set("codec", Function::new(ctx.clone(), codec)?)?;
    Ok(object)
}

#[derive(Clone, Copy, PartialEq)]
enum Format {
    Gzip,
    Zlib,
    Raw,
}

type Step = Box<dyn FnMut(&[u8], bool) -> std::result::Result<Vec<u8>, &'static str>>;

/// The returned function takes `(new data, whether it is the end)` and returns one chunk of output,
/// or `null` when it needs more data.
fn codec<'js>(ctx: Ctx<'js>, format: String, compress: bool) -> Result<Function<'js>> {
    let format = match format.as_str() {
        "gzip" => Format::Gzip,
        "deflate" => Format::Zlib,
        "deflate-raw" => Format::Raw,
        other => {
            return Err(Exception::throw_type(
                &ctx,
                &format!("unsupported compression format \"{other}\""),
            ));
        }
    };
    let mut step: Step = if compress {
        let mut deflater = Deflater::new(format);
        Box::new(move |input, finish| Ok(deflater.step(input, finish)))
    } else {
        let mut inflater = Inflater::new(format);
        Box::new(move |input, finish| inflater.step(input, finish))
    };
    Function::new(
        ctx,
        MutFn::new(
            move |ctx: Ctx<'js>, input: Option<Bytes<'js>>, finish: bool| {
                let input = input
                    .map(|i| read(&ctx, &i))
                    .transpose()?
                    .unwrap_or_default();
                match step(&input, finish) {
                    Ok(out) if out.is_empty() => Ok(None),
                    Ok(out) => write(&ctx, &out).map(Some),
                    Err(message) => Err(Exception::throw_type(&ctx, message)),
                }
            },
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::{inflater::gzip_header, *};

    fn inflate(
        format: Format,
        data: &[u8],
        piece: usize,
    ) -> std::result::Result<Vec<u8>, &'static str> {
        let mut inflater = Inflater::new(format);
        let mut all = vec![];
        for (chunk, finish) in data
            .chunks(piece)
            .map(|c| (c, false))
            .chain([(&[][..], true)])
        {
            let mut out = inflater.step(chunk, finish)?;
            while !out.is_empty() {
                assert!(out.len() <= CHUNK);
                all.append(&mut out);
                out = inflater.step(&[], finish)?;
            }
        }
        Ok(all)
    }

    fn deflate(format: Format, data: &[u8]) -> Vec<u8> {
        let mut deflater = Deflater::new(format);
        let mut all = vec![];
        for (chunk, finish) in [(data, false), (&[][..], true)] {
            let mut out = deflater.step(chunk, finish);
            while !out.is_empty() {
                all.append(&mut out);
                out = deflater.step(&[], finish);
            }
        }
        all
    }

    #[test]
    fn output_is_split_into_bounded_chunks_for_any_input_split() {
        let source = vec![b'x'; 3_000_000];
        for format in [Format::Gzip, Format::Zlib, Format::Raw] {
            let packed = deflate(format, &source);
            assert!(packed.len() < 20_000);
            for piece in [1, 7, packed.len()] {
                assert_eq!(inflate(format, &packed, piece).as_deref(), Ok(&source[..]));
            }
        }
    }

    #[test]
    fn incompressible_data_survives() {
        let mut seed = 1_u32;
        let source: Vec<u8> = std::iter::repeat_with(|| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 24) as u8
        })
        .take(300_000)
        .collect();
        assert_eq!(
            inflate(Format::Gzip, &deflate(Format::Gzip, &source), 4096),
            Ok(source)
        );
    }

    #[test]
    fn gzip_header_with_every_optional_field_is_skipped() {
        let mut data = vec![0x1f, 0x8b, 8, 4 | 8 | 16 | 2, 0, 0, 0, 0, 0, 3, 2, 0, 9, 9];
        data.extend(b"name\0note\0\xaa\xbb");
        let size = data.len();
        for cut in 0..size {
            assert_eq!(gzip_header(&data[..cut]), Ok(None), "cut at byte {cut}");
        }
        data.push(0x55);
        assert_eq!(gzip_header(&data), Ok(Some(size)));
    }
}
