// @pdfjet/core/draw in Cloudflare Workers: the module that workers.js
// bundles, ready before the first request.
import { init } from "./workers.js";
import { restarted } from "./core.js";
import { setLoader } from "./drawing.js";

setLoader(async () => {
    if (restarted()) await restarted();
});

export { init };
export {
    PDF, Font, Page, TextLine, TextBlock, Paragraph, TextFrame, Rect, Line, Image, BigTable, Barcode, QRCode, ErrorCorrectionLevel,
    CheckBox, RadioButton, Mark, Path, Point, CapStyle, JoinStyle, SVGImage, Table, Cell, Border,
    Color, Letter, Legal, A3, A4, A5, Compliance, Alignment, StructElem, PdfjetError,
} from "./drawing.js";
export { prepareFont, PreparedFont } from "./core.js";
