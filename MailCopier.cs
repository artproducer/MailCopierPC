using System;
using System.IO;
using System.IO.Pipes;
using System.Windows.Forms;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Threading;
using System.Runtime.InteropServices;
using System.Reflection;

[assembly: AssemblyTitle("MailCopier")]
[assembly: AssemblyDescription("Copia emails al portapapeles al hacer clic en cualquier enlace mailto:")]
[assembly: AssemblyCompany("@artistaproducer")]
[assembly: AssemblyProduct("MailCopier")]
[assembly: AssemblyCopyright("2026")]
[assembly: AssemblyVersion("1.0.0.0")]
[assembly: AssemblyFileVersion("1.0.0.0")]

namespace MailCopier
{
    static class Program
    {
        const string MutexName = "MailCopier_SingleInstance_Mutex";
        const string PipeName  = "MailCopier_IPC_Pipe";

        [STAThread]
        static void Main(string[] args)
        {
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);

            string email = ParseEmail(args);

            bool createdNew;
            var mutex = new Mutex(true, MutexName, out createdNew);

            if (!createdNew)
            {
                // Ya hay una instancia corriendo → enviarle el email y salir
                if (!string.IsNullOrEmpty(email))
                    SendToPrimary(email, PipeName);
                mutex.Close();
                return;
            }

            // Primera instancia → abrir la ventana oculta del tray
            try
            {
                Application.Run(new TrayHost(email, PipeName));
            }
            finally
            {
                mutex.ReleaseMutex();
                mutex.Close();
            }
        }

        static string ParseEmail(string[] args)
        {
            if (args.Length == 0) return "";
            string arg = args[0];
            if (arg.StartsWith("mailto:", StringComparison.OrdinalIgnoreCase))
                arg = arg.Substring(7);
            int q = arg.IndexOf('?');
            if (q >= 0) arg = arg.Substring(0, q);
            return Uri.UnescapeDataString(arg).Trim();
        }

        static void SendToPrimary(string email, string pipeName)
        {
            try
            {
                using (var client = new NamedPipeClientStream(".", pipeName, PipeDirection.Out))
                {
                    client.Connect(1500);
                    using (var sw = new StreamWriter(client))
                        sw.WriteLine(email);
                }
            }
            catch { }
        }
    }

    // ────────────────────────────────────────────────────────────────────────────
    //  TrayHost: Form invisible que actúa como message-pump del UI thread
    //  y aloja el NotifyIcon del system tray
    // ────────────────────────────────────────────────────────────────────────────
    class TrayHost : Form
    {
        private NotifyIcon trayIcon;
        private Thread     pipeThread;
        private bool       running    = true;
        private ToastForm  currentToast;
        private string     pipeName;

        public TrayHost(string firstEmail, string pipe)
        {
            this.pipeName = pipe;

            // Ventana completamente invisible
            this.Text            = "MailCopier";
            this.ShowInTaskbar   = false;
            this.WindowState     = FormWindowState.Minimized;
            this.FormBorderStyle = FormBorderStyle.None;
            this.Size            = new Size(1, 1);
            this.Opacity         = 0;

            SetupTray();
            StartPipeServer();

            if (!string.IsNullOrEmpty(firstEmail))
            {
                // Pequeño delay para que el form esté listo
                var t = new System.Windows.Forms.Timer { Interval = 200 };
                t.Tick += delegate
                {
                    t.Stop();
                    t.Dispose();
                    HandleEmail(firstEmail);
                };
                t.Start();
            }
        }

        protected override void SetVisibleCore(bool value)
        {
            // Nunca mostrarse
            if (!IsHandleCreated) CreateHandle();
            base.SetVisibleCore(false);
        }

        private void SetupTray()
        {
            string installDir = Path.GetDirectoryName(Assembly.GetExecutingAssembly().Location);
            Icon icon = null;
            string icoPath = Path.Combine(installDir, "icon.ico");
            if (File.Exists(icoPath))
                try { icon = new Icon(icoPath); } catch { }
            if (icon == null) icon = SystemIcons.Application;

            var menu      = new ContextMenuStrip();
            var titleItem = new ToolStripMenuItem("MailCopier — activo");
            titleItem.Enabled = false;
            var exitItem  = new ToolStripMenuItem("Salir");
            exitItem.Click += delegate { ExitApp(); };

            menu.Items.Add(titleItem);
            menu.Items.Add(new ToolStripSeparator());
            menu.Items.Add(exitItem);

            trayIcon = new NotifyIcon
            {
                Icon             = icon,
                Text             = "MailCopier — listo para copiar emails",
                Visible          = true,
                ContextMenuStrip = menu
            };
        }

        private void StartPipeServer()
        {
            pipeThread = new Thread(PipeLoop);
            pipeThread.IsBackground = true;
            pipeThread.Start();
        }

        private void PipeLoop()
        {
            while (running)
            {
                try
                {
                    using (var server = new NamedPipeServerStream(
                        pipeName, PipeDirection.In, 1,
                        PipeTransmissionMode.Byte, PipeOptions.Asynchronous))
                    {
                        server.WaitForConnection();
                        using (var sr = new StreamReader(server))
                        {
                            string email = sr.ReadLine();
                            if (!string.IsNullOrEmpty(email))
                            {
                                string captured = email;
                                this.BeginInvoke(new Action(delegate { HandleEmail(captured); }));
                            }
                        }
                    }
                }
                catch (ObjectDisposedException) { break; }
                catch (ThreadAbortException)  { break; }
                catch { Thread.Sleep(200); }
            }
        }

        private void HandleEmail(string email)
        {
            try { Clipboard.SetText(email); } catch { }

            if (currentToast != null && !currentToast.IsDisposed && currentToast.Visible)
            {
                currentToast.ReplaceEmail(email);
            }
            else
            {
                currentToast = new ToastForm(email);
                currentToast.Show();
            }
        }

        private void ExitApp()
        {
            running = false;
            trayIcon.Visible = false;
            trayIcon.Dispose();
            Application.Exit();
        }

        protected override void OnFormClosed(FormClosedEventArgs e)
        {
            running = false;
            base.OnFormClosed(e);
        }
    }

    // ────────────────────────────────────────────────────────────────────────────
    //  ToastForm: notificación flotante
    // ────────────────────────────────────────────────────────────────────────────
    public class ToastForm : Form
    {
        private System.Windows.Forms.Timer fadeTimer;
        private System.Windows.Forms.Timer closeTimer;
        private float  opacity   = 0f;
        private bool   fadingOut = false;
        private Label  titleLabel;
        private Label  subLabel;

        [DllImport("dwmapi.dll", PreserveSig = false)]
        static extern void DwmSetWindowAttribute(IntPtr hwnd, int attr, ref int attrValue, int attrSize);

        public ToastForm(string email)
        {
            InitializeComponent(email);
            PositionWindow();
            SetupTimers();
        }

        public void ReplaceEmail(string newEmail)
        {
            string display = newEmail.Length > 40 ? newEmail.Substring(0, 37) + "..." : newEmail;
            titleLabel.Text = "Copiado al portapapeles";
            subLabel.Text   = display;

            fadingOut = false;
            opacity   = 1f;
            this.Opacity = 1f;
            fadeTimer.Stop();
            closeTimer.Stop();
            closeTimer.Interval = 1000;
            closeTimer.Start();
        }

        private void InitializeComponent(string email)
        {
            this.FormBorderStyle = FormBorderStyle.None;
            this.ShowInTaskbar   = false;
            this.TopMost         = true;
            this.StartPosition   = FormStartPosition.Manual;
            this.Size            = new Size(360, 90);
            this.Opacity         = 0;
            this.BackColor       = Color.FromArgb(18, 18, 18);
            this.DoubleBuffered  = true;
            this.Region          = new Region(RoundedRect(new Rectangle(0, 0, 360, 90), 12));

            try { int pref = 2; DwmSetWindowAttribute(this.Handle, 33, ref pref, sizeof(int)); } catch { }

            string installDir = Path.GetDirectoryName(Assembly.GetExecutingAssembly().Location);
            string icoPath = Path.Combine(installDir, "icon.ico");
            if (File.Exists(icoPath)) try { this.Icon = new Icon(icoPath); } catch { }


            PictureBox iconBox = new PictureBox
            {
                Location  = new Point(16, 16),
                Size      = new Size(52, 52),
                SizeMode  = PictureBoxSizeMode.Zoom,
                BackColor = Color.Transparent
            };
            string pngPath = Path.Combine(installDir, "icon.png");
            if (File.Exists(pngPath)) try { iconBox.Image = Image.FromFile(pngPath); } catch { }

            titleLabel = new Label
            {
                Font      = new Font("Segoe UI", 9.5f, FontStyle.Bold),
                ForeColor = Color.FromArgb(0, 210, 130),
                Location  = new Point(80, 14),
                Size      = new Size(268, 22),
                Text      = email != null ? "Copiado al portapapeles" : "MailCopier activo",
                TextAlign = ContentAlignment.MiddleLeft
            };

            subLabel = new Label
            {
                Location  = new Point(80, 38),
                Size      = new Size(268, 38),
                TextAlign = ContentAlignment.MiddleLeft
            };

            if (email != null)
            {
                string display = email.Length > 40 ? email.Substring(0, 37) + "..." : email;
                subLabel.Text      = display;
                subLabel.Font      = new Font("Consolas", 8.5f);
                subLabel.ForeColor = Color.White;
            }
            else
            {
                subLabel.Text      = "Listo para copiar emails";
                subLabel.Font      = new Font("Segoe UI", 8f);
                subLabel.ForeColor = Color.FromArgb(155, 165, 160);
            }

            this.Controls.Add(iconBox);
            this.Controls.Add(titleLabel);
            this.Controls.Add(subLabel);
        }

        private GraphicsPath RoundedRect(Rectangle bounds, int radius)
        {
            int d = radius * 2;
            var path = new GraphicsPath();
            path.AddArc(bounds.X, bounds.Y, d, d, 180, 90);
            path.AddArc(bounds.Right - d, bounds.Y, d, d, 270, 90);
            path.AddArc(bounds.Right - d, bounds.Bottom - d, d, d, 0, 90);
            path.AddArc(bounds.X, bounds.Bottom - d, d, d, 90, 90);
            path.CloseFigure();
            return path;
        }

        protected override void OnPaint(PaintEventArgs e)
        {
            base.OnPaint(e);
        }

        private void PositionWindow()
        {
            Rectangle wa = Screen.PrimaryScreen.WorkingArea;
            this.Location = new Point(wa.Right - Width - 16, wa.Bottom - Height - 16);
        }

        private void SetupTimers()
        {
            fadeTimer = new System.Windows.Forms.Timer { Interval = 15 };
            fadeTimer.Tick += OnFadeTick;
            fadeTimer.Start();

            closeTimer = new System.Windows.Forms.Timer { Interval = 1000 };
            closeTimer.Tick += delegate { closeTimer.Stop(); StartFadeOut(); };
            closeTimer.Start();
        }

        public void StartFadeOut()
        {
            if (!fadingOut)
            {
                fadingOut = true;
                if (!fadeTimer.Enabled) fadeTimer.Start();
            }
        }

        private void OnFadeTick(object sender, EventArgs e)
        {
            if (!fadingOut)
            {
                opacity = Math.Min(1f, opacity + 0.10f);
                this.Opacity = opacity;
                if (opacity >= 1f) fadeTimer.Stop();
            }
            else
            {
                opacity = Math.Max(0f, opacity - 0.08f);
                this.Opacity = opacity;
                if (opacity <= 0f) this.Hide();
            }
        }

        protected override void OnControlAdded(ControlEventArgs e)
        {
            base.OnControlAdded(e);
            e.Control.Click      += delegate { StartFadeOut(); };
            e.Control.MouseEnter += delegate { closeTimer.Stop(); };
            e.Control.MouseLeave += delegate { if (!fadingOut) { closeTimer.Interval = 1500; closeTimer.Start(); } };
        }

        protected override void OnMouseClick(MouseEventArgs e)  { base.OnMouseClick(e); StartFadeOut(); }
        protected override void OnMouseEnter(EventArgs e)       { base.OnMouseEnter(e); closeTimer.Stop(); }
        protected override void OnMouseLeave(EventArgs e)
        {
            base.OnMouseLeave(e);
            if (!fadingOut) { closeTimer.Interval = 1500; closeTimer.Start(); }
        }
    }
}
