import { Head, usePoll } from '@inertiajs/react';

interface Props {
    name: string;
    /** How far the screen is turned clockwise to fit the device's panel, in degrees. */
    rotation: number;
    screen_url: string | null;
}

export default function Mirror({ name, rotation, screen_url }: Props) {
    usePoll(15_000);

    const isSideways = rotation % 180 !== 0;

    return (
        <>
            <Head title={name} />
            <main className="flex h-dvh items-center justify-center overflow-hidden bg-white">
                {screen_url ? (
                    <img
                        src={screen_url}
                        alt={`What ${name} is showing`}
                        style={{ rotate: `${-rotation}deg` }}
                        className={`max-w-none shrink-0 object-contain ${isSideways ? 'h-[100vw] w-[100dvh]' : 'h-dvh w-screen'}`}
                    />
                ) : (
                    <p className="text-stone-600">Nothing sent yet</p>
                )}
            </main>
        </>
    );
}
