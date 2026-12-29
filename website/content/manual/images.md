+++
title = "Images"
description = "Paste pictures, and show pictures from your folder or the web."
weight = 50
[params]
group = "Write"
+++

## Paste a picture

Copy a picture or a screenshot, then press <kbd>Ctrl+V</kbd> in the text. md-editor saves it as a PNG in a folder named `assets` next to your file, and adds the link.

![Pasting an image](/gifs/06-images.gif)

## Use a picture you already have

Write the path from your Markdown file to the picture:

```md
![The lake at dusk](assets/lake.png)
```

## Pictures from the web

An `http` or `https` address works too. md-editor downloads the picture once and keeps a copy, so it also shows when you are offline.

![Images from the web](/gifs/27-web-images.gif)
