// @pdfjet/core/draw in Node, Deno and browsers: the classes of drawing.js,
// the module loaded at the first PDF.create(), or by init() before it.
import { init, loadingModule } from "./index.js";
import { ready, restarted } from "./core.js";
import { setLoader } from "./drawing.js";

setLoader(async () => {
    if (restarted()) await restarted();
    // As pdf() waits: for the module, and for a load of another under way
    if (!ready() || loadingModule()) await init();
});

export { init };
export {
    PDF, Font, Page, TextLine, TextBlock, Paragraph, TextFrame, Rect, Line, Image, BigTable, Barcode, QRCode, ErrorCorrectionLevel,
    CheckBox, RadioButton, Mark, Path, Point, CapStyle, JoinStyle, SVGImage, Table, Cell, Border,
    Color, Letter, Legal, A3, A4, A5, Compliance, Alignment, StructElem, PdfjetError,
} from "./drawing.js";
export { prepareFont, PreparedFont } from "./core.js";
