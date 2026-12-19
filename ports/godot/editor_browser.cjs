const {chromium} = require("playwright-core");
const {spawn} = require("node:child_process");
const readline = require("node:readline");
const assert = require("node:assert/strict");
const fs = require("node:fs");
async function main() {
    const [, , exe, project, scene, file, mode, device, overlap] = process.argv;
    const spatial = mode === "3d";
    const child = spawn(exe, [project, "res://" + scene + ".tscn", file, "240", "144", device,
        ...(spatial ? ["--3d"] : []), "--editor", "--chrome"], {stdio:["ignore", "pipe", "inherit"]});
    const timeout = setTimeout(() => child.kill(), 900000);
    let browser;
    try {
        browser = await chromium.launch({channel:"chrome"});
        const page = await browser.newPage({viewport:{width:1200, height:740}});
        const errors = [];
        page.on("pageerror", error => errors.push(error.message));
        const lines = readline.createInterface({input:child.stdout});
        let url;
        for await (const line of lines) {
            if (line.startsWith("Editor ")) {
                url = line.slice(7);
                break;
            }
        }
        assert.ok(url);
        await page.goto(url);
        const ready = () => page.waitForFunction(() => document.title === "Honk Scene Editor" && !busy);
        await ready();
        const click = async (x, y) => {
            await page.mouse.click(x, y);
            await ready();
        };
        const save = async i => {
            await click(1120, 28);
            fs.renameSync(file, file + "." + i);
        };
        assert.ok(!fs.existsSync(file));
        const rgb = (x, y) => page.locator("canvas").evaluate((canvas, [x, y]) => {
            const [r, g, b] = canvas.getContext("2d").getImageData(x, y, 1, 1).data;
            return (r << 16) | (g << 8) | b;
        }, [x, y]);
        assert.equal(await rgb(18, 20), 0x63dcbd);
        assert.equal(await rgb(20, 65), 0x192130);
        const original = await rgb(550, 350);
        await save(0);
        await click(120, 120 + (spatial ? 3 : 13) * 28);
        assert.equal(await rgb(202, 120 + (spatial ? 3 : 13) * 28), 0x18584f);
        await click(1030, 197);
        await save(1);
        await click(1030, 197);
        await click(1005, 276);
        await page.keyboard.type(spatial ? "-1.25" : "146.5");
        await ready();
        if (spatial && overlap === "separate") {
            await click(1130, 276);
            await page.keyboard.type("0.125");
            await ready();
        }
        await click(1130, 317);
        await save(2);
        await click(840, 27);
        await save(3);
        await click(930, 27);
        await save(4);
        await click(1012, 27);
        await save(5);
        assert.equal(await rgb(550, 350), original);
        if (!spatial) {
            for (const [i, value] of ["-11", "1.0000000000000001", "1e-400", "+000000000000000000000051"].entries()) {
                await click(1005, 393);
                await page.keyboard.type(value);
                await ready();
                await click(1130, 393);
                await save(i + 6);
            }
            await click(840, 27);
            await save(10);
        }
        assert.deepEqual(errors, []);
        console.log(mode + " Chrome editor exported states");
    } finally {
        clearTimeout(timeout);
        child.kill();
        if (browser) await browser.close();
    }
}
main().catch(error => {
    console.error(error);
    process.exitCode = 1;
});
