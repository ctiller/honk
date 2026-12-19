// Exercise the live UI, the Honk renderer and the downloaded offline page.
const {strict: assert} = require("node:assert");
const {spawn} = require("node:child_process");
const {once} = require("node:events");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const readline = require("node:readline");
const {pathToFileURL} = require("node:url");
const {chromium} = require("playwright-core");

async function session(browser, dir, mode) {
    const mesh = mode === "3d";
    const original = path.join(dir, mode + ".html");
    const source = mesh ? "res://primitive/stage.tscn" : "res://harbor.tscn";
    const exe = path.resolve(process.argv[2]);
    const child = spawn(exe, [path.join(__dirname, "fixtures"), source, original,
        "240", "144", ...(mesh ? ["--3d"] : []), "--live"], {stdio:["ignore", "pipe", "inherit"]});
    const stopped = once(child, "close");
    const timer = setTimeout(() => child.kill(), 900000);
    try {
        const lines = readline.createInterface({input: child.stdout});
        let url;
        for await (const line of lines) {
            if (line.startsWith("Live http://127.0.0.1:")) {
                url = line.slice(5);
                break;
            }
        }
        assert.ok(url, "inspector did not start");
        const page = await browser.newPage();
        const errors = [];
        page.on("pageerror", err => errors.push(err.message));
        await page.goto(url);
        const base = fs.readFileSync(original);
        const pixels = () => page.locator("canvas").evaluate(canvas => canvas.toDataURL());
        const before = await pixels();
        const select = name => page.getByRole("button", {name, exact:true}).click();
        const state = text => page.getByText(text, {exact:true}).waitFor({timeout:720000});
        await select(mesh ? "Left" : "Sailboat");
        await select("Hide node");
        await state("1 change");
        const hidden = await pixels();
        assert.notEqual(hidden, before);
        await select("Show node");
        await state("2 changes");
        assert.equal(await pixels(), before);
        await page.locator("#edit input").first().fill(mesh ? "-1.25" : "146.5");
        await select("Set Position");
        await state("3 changes");
        assert.match(await page.locator("dl").innerText(), mesh ? /-1\.25, 0, 0/ : /146\.5, 119/);
        const moved = await pixels();
        assert.notEqual(moved, before);
        await select("Undo");
        await state("2 changes");
        assert.equal(await pixels(), before);
        await select("Redo");
        await state("3 changes");
        assert.equal(await pixels(), moved);
        if (!mesh) {
            await page.locator("#edit input").last().fill("-4");
            await select("Set Z index");
            await state("4 changes");
            assert.match(await page.locator("dl").innerText(), /Z index\s+-4/);
            assert.notEqual(await pixels(), moved);
            await select("Undo");
            await state("3 changes");
        }
        const downloading = page.waitForEvent("download");
        await select("Download snapshot");
        const snapshot = path.join(dir, "download.html");
        await (await downloading).saveAs(snapshot);
        const offline = await browser.newPage();
        await offline.goto(pathToFileURL(snapshot).href);
        assert.equal(await offline.locator("#actions").isVisible(), false);
        assert.equal(await offline.locator("canvas").evaluate(canvas => canvas.toDataURL()), moved);
        await offline.close();
        await select("Reset");
        await state("Original scene");
        assert.equal(await pixels(), before);
        await select("Hide node");
        await state("1 change");
        assert.ok(await page.locator("#redo").isDisabled());
        assert.deepEqual(fs.readFileSync(original), base);
        assert.deepEqual(errors, []);
        await page.close();
        console.log(mode + " live browser passed");
    } finally {
        clearTimeout(timer);
        child.kill();
        await stopped;
    }
}

async function main() {
    const modes = process.argv[3] ? [process.argv[3]] : ["2d", "3d"];
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "preview "));
    try {
        const browser = await chromium.launch({channel:"chrome"});
        try {
            for (const mode of modes) await session(browser, dir, mode);
        } finally {
            await browser.close();
        }
    } finally {
        fs.rmSync(dir, {recursive:true, force:true});
    }
}

main().catch(error => {
    console.error(error);
    process.exitCode = 1;
});
