// Copyright (c) ppy Pty Ltd <contact@ppy.sh>. Licensed under the MIT Licence.
// See the LICENCE file in the repository root for full licence text.

using System;
using System.Runtime.InteropServices;
using System.Text;

namespace osu.Game.Graphics
{
    public enum RustGraphicsBackend
    {
        Auto = 0,
        Vulkan = 1,
        OpenGL = 2,
        OpenGLES = 3,
    }

    public enum RustGraphicsPlatform
    {
        None = 0,
        Win32 = 1,
        Xlib = 2,
        Wayland = 3,
        Android = 4,
    }

    public sealed class RustGraphics : IDisposable
    {
        private bool disposed;

        public bool Initialize(RustGraphicsBackend backend)
        {
            ObjectDisposedException.ThrowIf(disposed, this);

            return osu_graphics_init((uint)backend) == 0;
        }

        public bool InitializeSurface(
            RustGraphicsBackend backend,
            RustGraphicsPlatform platform,
            nint display,
            nint window,
            uint width,
            uint height)
        {
            ObjectDisposedException.ThrowIf(disposed, this);
            return osu_graphics_init_surface(
                (uint)backend,
                (uint)platform,
                display,
                window,
                width,
                height) == 0;
        }

        public bool Frame(uint width, uint height) => osu_graphics_frame(width, height) == 0;

        public string BackendName
        {
            get
            {
                Span<byte> buffer = stackalloc byte[32];
                unsafe
                {
                    fixed (byte* pointer = buffer)
                        osu_graphics_backend_name((nint)pointer, (nuint)buffer.Length);

                    var terminator = buffer.IndexOf((byte)0);
                    if (terminator >= 0)
                        buffer = buffer[..terminator];
                }

                return Encoding.UTF8.GetString(buffer);
            }
        }

        public void Dispose()
        {
            if (disposed)
                return;

            osu_graphics_shutdown();
            disposed = true;
        }

        [DllImport("osu_graphics", CallingConvention = CallingConvention.Cdecl)]
        private static extern int osu_graphics_init(uint backend);

        [DllImport("osu_graphics", CallingConvention = CallingConvention.Cdecl)]
        private static extern int osu_graphics_init_surface(
            uint backend,
            uint platform,
            nint display,
            nint window,
            uint width,
            uint height);

        [DllImport("osu_graphics", CallingConvention = CallingConvention.Cdecl)]
        private static extern int osu_graphics_frame(uint width, uint height);

        [DllImport("osu_graphics", CallingConvention = CallingConvention.Cdecl)]
        private static extern void osu_graphics_shutdown();

        [DllImport("osu_graphics", CallingConvention = CallingConvention.Cdecl)]
        private static extern int osu_graphics_backend_name(nint output, nuint outputLength);
    }
}
