// Text, lines and shades at a range of sizes, to show how much detail a panel can hold.
const pangram = 'the quick brown fox jumps over the lazy dog 0123456789';

const fonts = [
    { font: 'Inter', sizes: [8, 9, 10, 11, 12, 14, 16, 20, 24, 32, 48] },
    { font: 'Tiny5', sizes: [8, 16, 24] },
    { font: 'Instrument Serif', sizes: [16, 24, 32] },
];

const tinyParagraph = `Tiny5 at 8 px, 9 px apart
This is a pixel font, drawn on
the same grid as the screen,
so each stroke is exactly one
pixel wide and stays sharp.
09:00 Stand-up
10:30 Dentist, High Street
13:00 Lunch with Sam
15:45 School run
18:20 Train, platform 4
Mon 7° Tue 9° Wed 4° Thu 6°`.split('\n');

const interParagraph = `Inter at 11 px, 14 apart
An ordinary font, with
edges rounded to the
nearest whole pixel.
09:00 Stand-up
10:30 Dentist
13:00 Lunch with Sam`.split('\n');

// How often each pixel in a four by four block turns black as a grey gets darker.
const dither = [
    [0, 8, 2, 10],
    [12, 4, 14, 6],
    [3, 11, 1, 9],
    [15, 7, 13, 5],
];

export default definePlugin({
    render(_, { width, height }) {
        return (
            <g font-family="Inter" font-weight="500" font-size="12">
                {/* The outermost pixels, to show whether the bezel hides any. */}
                <path d={`M0 0h${width}v${height}h-${width}zM1 1v${height - 2}h${width - 2}v-${height - 2}z`} />

                <text x="16" y="26" font-size="16">
                    Ferropaper test card
                </text>
                <text x={width - 16} y="26" text-anchor="end">
                    {width} × {height}, black and white
                </text>

                <Samples width={width} height={height} />

                {width >= 800 && height >= 480 && <Patterns />}
            </g>
        );
    },
});

// Beside the samples, where only a full screen has room for them.
function Patterns() {
    return (
        <>
            <text x="504" y="54">
                Lines: 1, 2, 3 and 4 px
            </text>
            <path d="M504 62h280v1h-280zM504 69h280v2h-280zM504 77h280v3h-280zM504 86h280v4h-280z" />

            <text x="504" y="112">
                Stripes: 1, 2 and 3 px
            </text>
            {[1, 2, 3].map((size, i) => (
                <>
                    <Pixels x={504 + i * 48} y={120} isBlack={(x) => cell(x, size) % 2 === 0} />
                    <Pixels x={648 + i * 48} y={120} isBlack={(x, y) => cell(y, size) % 2 === 0} />
                </>
            ))}

            <text x="504" y="180">
                Checks: 1, 2, 3, 4, 6 and 8 px
            </text>
            {[1, 2, 3, 4, 6, 8].map((size, i) => (
                <Pixels x={504 + i * 48} y={188} isBlack={(x, y) => (cell(x, size) + cell(y, size)) % 2 === 0} />
            ))}

            <text x="504" y="248">
                Dithered greys: 1/8 to 8/8 black
            </text>
            {[1, 2, 3, 4, 5, 6, 7, 8].map((shade, i) => (
                <Pixels x={504 + i * 35} y={256} width={35} isBlack={(x, y) => dither[y % 4][x % 4] < shade * 2} />
            ))}

            <text x="504" y="316">
                Squares: 1, 2, 3, 4, 6, 8, 12 and 16 px
            </text>
            {[1, 2, 3, 4, 6, 8, 12, 16].map((size, i) => (
                <rect x={504 + i * 35} y="324" width={size} height={size} />
            ))}

            {tinyParagraph.map((line, i) => (
                <text x="504" y={368 + i * 9} font-family="Tiny5" font-weight="400" font-size="8">
                    {line}
                </text>
            ))}
            {interParagraph.map((line, i) => (
                <text x="648" y={370 + i * 14} font-size="11">
                    {line}
                </text>
            ))}
        </>
    );
}

function Samples({ width, height }: { width: number; height: number }) {
    let y = 38;

    return fonts.map(({ font, sizes }) => {
        const rows = sizes.map((size) => {
            const sample = `${font}, ${pangram} `.slice(0, Math.floor((9 * Math.min(width, 800)) / 8 / size));
            y += size + 4;
            if (y > height - 8) return null;

            return (
                <>
                    <text x="16" y={y}>
                        {size}
                    </text>
                    <text x="36" y={y} font-family={font} font-weight={font === 'Inter' ? 500 : 400} font-size={size}>
                        {sample.slice(0, sample.lastIndexOf(' '))}
                    </text>
                </>
            );
        });
        y += 10;

        return rows;
    });
}

function cell(position: number, size: number) {
    return Math.floor(position / size);
}

interface PixelsProps {
    x: number;
    y: number;
    width?: number;
    height?: number;
    isBlack: (x: number, y: number) => boolean;
}

// Fills the pixels of a rectangle that `isBlack` picks, given their position within it.
function Pixels({ x: left, y: top, width = 40, height = 40, isBlack }: PixelsProps) {
    let path = '';

    for (let y = 0; y < height; y++) {
        for (let x = 0; x < width; x++) {
            if (isBlack(x, y)) path += `M${left + x} ${top + y}h1v1h-1z`;
        }
    }

    return <path d={path} shape-rendering="crispEdges" />;
}
