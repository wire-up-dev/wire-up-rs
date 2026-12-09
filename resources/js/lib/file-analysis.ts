import SparkMD5 from 'spark-md5';

export interface FileAnalysis {
    width: number | null;
    height: number | null;
    duration: number | null;
    thumbnail: Blob | null;
}

const empty: FileAnalysis = { width: null, height: null, duration: null, thumbnail: null };

const CHUNK_SIZE = 2 * 1024 * 1024;

export async function fileMd5(file: File): Promise<string> {
    const hash = new SparkMD5.ArrayBuffer();

    for (let offset = 0; offset < file.size; offset += CHUNK_SIZE) {
        hash.append(await file.slice(offset, offset + CHUNK_SIZE).arrayBuffer());
    }

    return hash.end();
}

export async function analyzeFile(file: File): Promise<FileAnalysis> {
    try {
        if (file.type === 'image/svg+xml') {
            return await analyzeSvg(file);
        }
        if (file.type.startsWith('image/')) {
            return await analyzeImage(file);
        }
        if (file.type.startsWith('audio/')) {
            return await analyzeAudio(file);
        }
        if (file.type.startsWith('video/')) {
            return await analyzeVideo(file);
        }
        if (file.type === 'application/pdf') {
            return await analyzePdf(file);
        }
    } catch {
        return empty;
    }

    return empty;
}

function analyzeImage(file: File): Promise<FileAnalysis> {
    return new Promise((resolve) => {
        const image = new Image();
        const url = URL.createObjectURL(file);

        image.onload = () => {
            URL.revokeObjectURL(url);
            resolve({ ...empty, width: image.naturalWidth, height: image.naturalHeight });
        };
        image.onerror = () => {
            URL.revokeObjectURL(url);
            resolve(empty);
        };
        image.src = url;
    });
}

async function analyzeSvg(file: File): Promise<FileAnalysis> {
    const svg = new DOMParser().parseFromString(await file.text(), 'image/svg+xml').documentElement;
    let width = parseInt(svg.getAttribute('width') ?? '', 10) || null;
    let height = parseInt(svg.getAttribute('height') ?? '', 10) || null;
    const viewBox = svg.getAttribute('viewBox');

    if ((!width || !height) && viewBox) {
        const [, , boxWidth, boxHeight] = viewBox
            .trim()
            .split(/[\s,]+/)
            .map(Number);

        width = width || Math.round(boxWidth ?? 0) || null;
        height = height || Math.round(boxHeight ?? 0) || null;
    }

    return { ...empty, width, height };
}

function analyzeAudio(file: File): Promise<FileAnalysis> {
    return new Promise((resolve) => {
        const audio = document.createElement('audio');
        const url = URL.createObjectURL(file);
        let settled = false;

        const finish = (result: FileAnalysis) => {
            if (settled) {
                return;
            }
            settled = true;
            URL.revokeObjectURL(url);
            audio.remove();
            resolve(result);
        };

        audio.preload = 'metadata';
        audio.onloadedmetadata = async () => {
            const duration = Number.isFinite(audio.duration) ? Math.round(audio.duration) : null;
            const thumbnail = await waveform(file).catch(() => null);

            finish({ ...empty, duration, thumbnail });
        };
        audio.onerror = () => finish(empty);
        audio.onabort = () => finish(empty);
        setTimeout(() => finish(empty), 8000);
        audio.src = url;
        audio.load();
    });
}

async function waveform(file: File, width = 500, height = 100): Promise<Blob | null> {
    const context = new OfflineAudioContext(1, 44100, 44100);
    const audio = await context.decodeAudioData(await file.arrayBuffer());
    const samples = audio.getChannelData(0);
    const bars = 1000;
    const blockSize = Math.max(1, Math.floor(samples.length / bars));
    const canvas = document.createElement('canvas');
    const drawing = canvas.getContext('2d');

    if (!drawing) {
        return null;
    }

    canvas.width = width;
    canvas.height = height;
    drawing.fillStyle = '#fff';
    drawing.fillRect(0, 0, width, height);
    drawing.strokeStyle = '#000';
    drawing.lineWidth = 1;
    drawing.beginPath();

    for (let bar = 0; bar < bars; bar++) {
        let sum = 0;

        for (let sample = 0; sample < blockSize; sample++) {
            sum += Math.abs(samples[bar * blockSize + sample] ?? 0);
        }

        const x = (bar / bars) * width;
        const peak = (sum / blockSize) * (height / 2);

        drawing.moveTo(x, height / 2 - peak);
        drawing.lineTo(x, height / 2 + peak);
    }

    drawing.stroke();

    return toBlob(canvas, 'image/png');
}

function analyzeVideo(file: File): Promise<FileAnalysis> {
    return new Promise((resolve) => {
        const video = document.createElement('video');
        const url = URL.createObjectURL(file);

        const finish = (result: FileAnalysis) => {
            URL.revokeObjectURL(url);
            video.remove();
            resolve(result);
        };

        video.preload = 'metadata';
        video.muted = true;
        video.onerror = () => finish(empty);
        video.onabort = () => finish(empty);
        video.onloadedmetadata = () => {
            const width = video.videoWidth;
            const height = video.videoHeight;
            const duration = Number.isFinite(video.duration) ? Math.floor(video.duration) : null;

            video.onseeked = async () => {
                const canvas = document.createElement('canvas');
                canvas.width = width;
                canvas.height = height;
                canvas.getContext('2d')?.drawImage(video, 0, 0, width, height);

                finish({ width, height, duration, thumbnail: await thumbnailOf(canvas).catch(() => null) });
            };
            video.currentTime = Math.min(1, (duration ?? 0) * 0.1);
        };
        video.src = url;
    });
}

async function analyzePdf(file: File): Promise<FileAnalysis> {
    const pdfjs = await import('pdfjs-dist');
    const worker = await import('pdfjs-dist/build/pdf.worker.min.mjs?url');

    pdfjs.GlobalWorkerOptions.workerSrc = worker.default;

    const pdf = await pdfjs.getDocument({ data: await file.arrayBuffer() }).promise;
    const page = await pdf.getPage(1);
    const viewport = page.getViewport({ scale: 1.5 });
    const canvas = document.createElement('canvas');

    canvas.width = viewport.width;
    canvas.height = viewport.height;
    await page.render({ canvas, viewport }).promise;

    return {
        ...empty,
        width: Math.round(viewport.width),
        height: Math.round(viewport.height),
        thumbnail: await thumbnailOf(canvas),
    };
}

async function thumbnailOf(canvas: HTMLCanvasElement, maxSize = 300): Promise<Blob | null> {
    const ratio = Math.min(maxSize / canvas.width, maxSize / canvas.height);
    const thumbnail = document.createElement('canvas');

    thumbnail.width = Math.max(1, Math.round(canvas.width * ratio));
    thumbnail.height = Math.max(1, Math.round(canvas.height * ratio));
    thumbnail.getContext('2d')?.drawImage(canvas, 0, 0, thumbnail.width, thumbnail.height);

    return toBlob(thumbnail, 'image/jpeg', 0.8);
}

function toBlob(canvas: HTMLCanvasElement, type: string, quality?: number): Promise<Blob | null> {
    return new Promise((resolve) => canvas.toBlob(resolve, type, quality));
}
