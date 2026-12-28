# Submission notes

What a store submission needs from a person and no file supplies. The listing
text is `store-listing.toml`, the Notes for certification are its
`microsoft-review-notes`, and what a release changed is `release-notes.toml`; the release apps push all of them. A
field edited here reaches nobody.

## Capability justification

Partner Center asks once, when `runFullTrust` is first declared, and keeps the
answer against the product. 500 characters, newlines counted.

> Slipcase is a full-trust Win32 desktop application packaged as MSIX. It
> needs this capability to run at all. It opens the container it was
> launched with, keeps a working copy in its own application data, and
> writes the container back when that copy is edited. It makes no network connection, needs no broad
> filesystem access, and uses no device.

## The answers a form asks

    Category                  Utilities
    Copyright and trademark   David M. Anderson
    Additional license terms  blank; the application is MIT and the
                              repository carries the license
    Privacy policy            https://excelano.com/legal/#slipcase
    Age rating                no objectionable content of any kind
    Export compliance         no encryption; it makes no network request
                              and implements no cryptography
    Price                     free

## Screenshots

Taken by `shots-winstore` from the recipe in `windows/shots.ps1`, over the
containers `demo-container.sh` builds, in each listing language: a container at
rest and the same container marked as downloaded, light then dark. Light leads
because Windows runs apps light by default.
