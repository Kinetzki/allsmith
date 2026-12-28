import type { Clip, ShippedApp } from "./shippedApp";

/** How much of a part of the window is green, from 0 to 1. */
export const greenIn = async (app: ShippedApp, clip: Clip) =>
  app.ask<number>(`(async () => {
    const bytes = Uint8Array.from(atob(${JSON.stringify(await app.picture(clip))}), (letter) => letter.charCodeAt(0));
    const image = await createImageBitmap(new Blob([bytes], { type: "image/png" }));
    const context = new OffscreenCanvas(image.width, image.height).getContext("2d");
    context.drawImage(image, 0, 0);
    const { data } = context.getImageData(0, 0, image.width, image.height);
    let green = 0;
    for (let at = 0; at < data.length; at += 4) {
      if (data[at + 1] > data[at] + 20 && data[at + 1] > data[at + 2] + 20) green += 1;
    }
    return green / (image.width * image.height);
  })()`);
