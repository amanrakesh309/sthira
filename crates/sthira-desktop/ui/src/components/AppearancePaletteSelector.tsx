import { Check } from 'lucide-react';
import { useTheme, type Palette } from '../context/ThemeContext';

const palettes: { id: Palette; name: string; description: string; colors: [string, string, string] }[] = [
  { id: 'default', name: 'Default', description: 'Warm stone and sage', colors: ['#faf8f3', '#f2ede4', '#49583d'] },
  { id: 'white', name: 'White', description: 'Quiet neutral', colors: ['#ffffff', '#f4f5f6', '#272c34'] },
  { id: 'sky', name: 'Sky', description: 'Cool blue', colors: ['#f9fbfd', '#eef3f8', '#2563b8'] },
  { id: 'meadow', name: 'Meadow', description: 'Soft botanical', colors: ['#f7faf3', '#eef3e9', '#187143'] },
  { id: 'paper', name: 'Paper', description: 'Cream and ochre', colors: ['#faf6ee', '#f3edde', '#805225'] },
  { id: 'sakura', name: 'Sakura', description: 'Blush and berry', colors: ['#fff8fb', '#f9eef4', '#a72c68'] },
  { id: 'light-brown', name: 'Light brown', description: 'Almond and walnut', colors: ['#fbf5ee', '#f1e8dd', '#7c5b43'] },
];

export function AppearancePaletteSelector() {
  const { palette, setPalette } = useTheme();
  return <fieldset className="appearance-palette-fieldset">
    <legend className="settings-section-title">Palette</legend>
    <p className="settings-section-sub">Choose a palette, then use Light, Dark or System appearance.</p>
    <div className="appearance-palette-grid">
      {palettes.map(option => <button type="button" key={option.id} aria-pressed={palette === option.id}
        className="appearance-palette-option" onClick={() => setPalette(option.id)}>
        <span className="appearance-palette-swatch" aria-hidden="true">
          {option.colors.map((color, index) => <span key={index} style={{ backgroundColor: color }} />)}
        </span>
        <span className="appearance-palette-label"><strong>{option.name}</strong><span>{option.description}</span></span>
        {palette === option.id && <Check className="appearance-palette-check" aria-hidden="true" />}
      </button>)}
    </div>
  </fieldset>;
}
