"""Download a voice model into the Hugging Face cache: `python download.py <repo_id>`.

The app shows progress by measuring the cache folder, so this prints nothing on success.
"""

import sys

from huggingface_hub import snapshot_download


def main():
    if len(sys.argv) != 2:
        sys.exit("usage: download.py <repo_id>")
    snapshot_download(sys.argv[1])


if __name__ == "__main__":
    main()
