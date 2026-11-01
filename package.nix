{ rustPlatform
, pkg-config
, makeWrapper
, llvmPackages
, mold
, lib
, openssl
, wayland
, libGL
, libxkbcommon
, ...
}:

rustPlatform.buildRustPackage {
  name = "crews";
  src = lib.cleanSource ./.;
  cargoLock = {
    lockFile = ./Cargo.lock;
  };
  nativeBuildInputs = [
    rustPlatform.bindgenHook
    pkg-config
    makeWrapper
    llvmPackages.clang
    mold
  ];
  buildInputs = [
    openssl
    wayland
  ];
  postInstall = ''
    mkdir -p $out/share/applications
    cp ${./resources/crews.desktop} $out/share/applications/crews.desktop
    substituteInPlace $out/share/applications/crews.desktop \
      --replace "Exec=Crews" "Exec=$out/bin/Crews"

    mkdir -p $out/share/icons/hicolor/scalable/apps
    cp ${./resources/crews.svg} $out/share/icons/hicolor/scalable/apps/crews.svg
    cp -r ${./resources} $out/share/resources
    cp -r ${./images} $out/share/images
  '';
  postFixup = ''
    wrapProgram $out/bin/Crews \
      --prefix LD_LIBRARY_PATH : ${lib.makeLibraryPath [openssl wayland libGL libxkbcommon]} \
      --set CREWS_RESOURCE_DIR $out/share/resources \
      --set CREWS_IMAGE_DIR $out/share/images
  '';
  shellHook = ''
    export LD_LIBRARY_PATH=${lib.makeLibraryPath [openssl wayland libGL libxkbcommon]}
  '';
  meta = with lib; {
    description = "Native, lightweight, unofficial client for Microsoft Teams";
    longDescription = ''
    Crews is a native, lightweight Microsoft Teams client built with Rust and iced. It only works
    with accounts that are part of an organization, such as school or work accounts.
    '';
    license = licenses.mpl20;
    platforms = platforms.unix;
    mainProgram = "Crews";
  };
}
